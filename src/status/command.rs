//! `ariane status`: the command line of [`super::change`] and
//! [`super::workflow`]. It writes at once and never commits.

use std::path::Path;
use std::process::ExitCode;

use anyhow::{Result, bail};
use serde_json::json;

use super::change::{self, Answer, Answers, Move, Plan, Refusal, Wait};
use super::workflow;
use crate::cli::{DependentsArgs, StatusArgs, StatusCommand};
use crate::closed;
use crate::item::Kind;
use crate::node::Category;
use crate::tree::{Item, NodePath, Tree};

/// Runs `ariane status`.
///
/// Exit code `1` means a refusal, nothing written; `2` that the status is
/// written but its tracker ticket was left for the owner to settle.
///
/// # Errors
///
/// Fails when the item cannot be found, or a file cannot be read or written.
pub fn run(
    root: &Path,
    tree: &Tree,
    args: &StatusArgs,
    here: Option<&NodePath>,
) -> Result<ExitCode> {
    match &args.command {
        Some(StatusCommand::Rename {
            node,
            old,
            new,
            json,
        }) => {
            let outcome = workflow::rename(tree, &NodePath::new(node), old, new)?;
            finish_workflow(
                outcome,
                *json,
                &format!("renamed `{old}` to `{new}` in `{node}`"),
            )
        }
        Some(StatusCommand::Remove {
            node,
            status,
            into,
            dependents,
            json,
        }) => {
            let answers = match answers(tree, dependents, here) {
                Ok(answers) => answers,
                Err(refusal) => return refused(&refusal, *json),
            };
            let outcome = workflow::remove(
                tree,
                &NodePath::new(node),
                status,
                into.as_deref(),
                &answers,
                &closed::today(),
            )?;
            finish_workflow(outcome, *json, &format!("removed `{status}` from `{node}`"))
        }
        None => change(root, tree, args, here),
    }
}

/// Changes the status of one item.
fn change(
    root: &Path,
    tree: &Tree,
    args: &StatusArgs,
    here: Option<&NodePath>,
) -> Result<ExitCode> {
    let (Some(reference), Some(status)) = (&args.reference, &args.status) else {
        bail!("say which item and which status: `ariane status <node>#<id> <status>`");
    };
    let item = crate::show::find(tree, reference, here)?;
    if let Err(refusal) = check(tree, item, status, args) {
        return refused(&refusal, args.json);
    }
    let answers = match answers(tree, &args.dependents, here) {
        Ok(answers) => answers,
        Err(refusal) => return refused(&refusal, args.json),
    };
    let wait = (!args.waiting_for.is_empty() || args.waiting_on.is_some()).then(|| Wait {
        people: args.waiting_for.clone(),
        on: args.waiting_on.clone(),
    });
    let moves = vec![Move {
        item,
        status: status.clone(),
        wait,
    }];
    let plan = match change::plan(tree, moves, &answers, &closed::today())? {
        Ok(plan) => plan,
        Err(refusal) => return refused(&refusal, args.json),
    };
    plan.write()?;
    let report = if args.no_sync {
        None
    } else {
        sync(root, &plan)
    };
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "moved": plan.moved,
                "removed": plan.removed,
                "kept": plan.kept,
                "synced": report.as_ref().and_then(|report| report.as_ref().ok()),
            }))?
        );
    } else {
        print_plan(&plan);
        match &report {
            Some(Ok(report)) => crate::monday::print_report(report),
            Some(Err(message)) => eprintln!("ariane: {message}"),
            None => {}
        }
    }
    let unsettled = match &report {
        Some(Ok(report)) => crate::monday::undecided(report),
        Some(Err(_)) => true,
        None => false,
    };
    Ok(if unsettled {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    })
}

/// What the command refuses before planning: a kind whose status it does
/// not write, an archived item, the status the item already has, and the
/// keys of waiting for a status outside the `waiting` category.
fn check(tree: &Tree, item: &Item, status: &str, args: &StatusArgs) -> Result<(), Refusal> {
    let reference = item.reference().unwrap_or_default();
    match item.kind {
        Kind::Question => {
            return Err(Refusal::Invalid(format!(
                "{reference} is a question: record its answer with `ariane answer`, or drop it with `ariane answer {reference} --drop`"
            )));
        }
        Kind::Ressource => {
            return Err(Refusal::Invalid(format!(
                "{reference} is a ressource, which carries no status"
            )));
        }
        _ => {}
    }
    if item.archived {
        return Err(Refusal::Invalid(format!(
            "{reference} is archived: its status is final"
        )));
    }
    if item.document.text("status") == Some(status) {
        return Err(Refusal::Invalid(format!(
            "{reference} is already `{status}`"
        )));
    }
    let waiting = tree.configs.category(&item.node, status) == Some(Category::Waiting);
    if !waiting && (!args.waiting_for.is_empty() || args.waiting_on.is_some()) {
        return Err(Refusal::Invalid(format!(
            "`--for` and `--on` go with a status of the `waiting` category, and `{status}` is not one"
        )));
    }
    let named = !args.waiting_for.is_empty() || !item.document.texts("waiting_for").is_empty();
    if waiting && !named {
        return Err(Refusal::Invalid(format!(
            "`{status}` waits for someone: say whom with `--for <handle>`"
        )));
    }
    Ok(())
}

/// Reads `--dependents` and `--dependent <ref>=<answer>`, each reference
/// resolved to `<node>#<id>`.
fn answers(
    tree: &Tree,
    args: &DependentsArgs,
    here: Option<&NodePath>,
) -> Result<Answers, Refusal> {
    let mut answers = Answers {
        all: args.all,
        ..Answers::default()
    };
    for raw in &args.each {
        let Some((reference, answer)) = raw.rsplit_once('=') else {
            return Err(Refusal::Invalid(format!(
                "`--dependent {raw}`: write `<node>#<id>=remove|drop|keep`"
            )));
        };
        let answer: Answer = answer.parse().map_err(|message: String| {
            Refusal::Invalid(format!("`--dependent {raw}`: {message}"))
        })?;
        let item = crate::show::find(tree, reference, here)
            .map_err(|error| Refusal::Invalid(format!("`--dependent {raw}`: {error}")))?;
        let Some(reference) = item.reference() else {
            return Err(Refusal::Invalid(format!(
                "`--dependent {raw}`: the item has no id"
            )));
        };
        answers.each.insert(reference, answer);
    }
    Ok(answers)
}

/// Sends the moved items to their tracker tickets; `None` when none is
/// bound, the failure's message when the tracker could not be reached.
fn sync(root: &Path, plan: &Plan) -> Option<Result<crate::monday::Report, String>> {
    let tree = match Tree::load(root) {
        Ok(tree) => tree,
        Err(error) => return Some(Err(format!("{error:#}"))),
    };
    let items: Vec<&Item> = plan
        .moved
        .iter()
        .filter_map(|moved| crate::show::find(&tree, &moved.reference, None).ok())
        .collect();
    match crate::monday::push(&tree, &items) {
        Ok(report) => report.map(Ok),
        Err(error) => Some(Err(format!(
            "the status is written, but not sent to monday: {error:#}; run `ariane sync monday --item <ref> --apply` once it can be"
        ))),
    }
}

/// Prints what a status change wrote.
fn print_plan(plan: &Plan) {
    for moved in &plan.moved {
        let with = moved
            .dropped_with
            .as_deref()
            .map(|dropped| format!("  (dropped with {dropped})"))
            .unwrap_or_default();
        println!(
            "{}  {} → {}{with}",
            moved.reference,
            moved.from.as_deref().unwrap_or("no status"),
            moved.to
        );
    }
    for removed in &plan.removed {
        println!(
            "{}  no longer depends on {}",
            removed.reference, removed.dependency
        );
    }
    for kept in &plan.kept {
        println!(
            "{}  still depends on {}, which is dropped: not ready",
            kept.reference, kept.dependency
        );
    }
}

/// Prints the outcome of a rename or a removal of a status.
fn finish_workflow(
    outcome: Result<workflow::Outcome, Refusal>,
    json: bool,
    done: &str,
) -> Result<ExitCode> {
    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(refusal) => return refused(&refusal, json),
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&outcome)?);
        return Ok(ExitCode::SUCCESS);
    }
    println!("{done}");
    match &outcome.plan {
        Some(plan) => print_plan(plan),
        None if !outcome.items.is_empty() => println!("rewrote {}", outcome.items.join(", ")),
        None => {}
    }
    Ok(ExitCode::SUCCESS)
}

/// Prints a refusal, with the dependents left without an answer under
/// `--json`, and exits `1`.
fn refused(refusal: &Refusal, json: bool) -> Result<ExitCode> {
    eprintln!("ariane: refused: {refusal}");
    if json {
        let dependents = match refusal {
            Refusal::Unanswered(dependents) => dependents.as_slice(),
            Refusal::Invalid(_) => &[],
        };
        let message = match refusal {
            Refusal::Invalid(message) => message.clone(),
            Refusal::Unanswered(_) => "dependents without an answer".to_owned(),
        };
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "refused": message,
                "dependents": dependents,
            }))?
        );
    }
    Ok(ExitCode::from(1))
}
