//! `ariane answer`: records the answer to a question, then offers to plan
//! the tasks it leads to (SPEC.md §1.3 "Asking and answering", ADR-0031).

use std::io::{BufRead, IsTerminal};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use yaml_serde::{Mapping, Value};

use crate::cli::AnswerArgs;
use crate::closed;
use crate::item::{self, Document, Header, Kind};
use crate::node::{Category, Effective};
use crate::relations::Index;
use crate::schema;
use crate::show;
use crate::tree::{self, NodePath, Tree};

/// The id chosen and, when it names a new option, the entry to add to
/// `options` first.
struct Answer {
    id_or_text: String,
    added_option: Option<Mapping>,
}

/// Resolves what `args` names as the answer against `options`, the
/// question's current ones: an existing option's id, free text without
/// options, or a new option added by `--other`.
///
/// # Errors
///
/// Fails when the option id is unknown, `--text` is used although the
/// question has options, `--other` is malformed, or its id is already one
/// of `options`, or none or more than one of `option`, `text`, `other` and
/// `drop` was given.
fn resolve(args: &AnswerArgs, reference: &str, options: &[(String, String)]) -> Result<Answer> {
    match (&args.option, &args.text, &args.other) {
        (Some(option), None, None) => {
            if !options.iter().any(|(id, _)| id == option) {
                bail!("`{option}` names no option of {reference}");
            }
            Ok(Answer {
                id_or_text: option.clone(),
                added_option: None,
            })
        }
        (None, Some(text), None) => {
            if !options.is_empty() {
                bail!("{reference} has options: give one, or --other, instead of --text");
            }
            Ok(Answer {
                id_or_text: text.clone(),
                added_option: None,
            })
        }
        (None, None, Some(other)) => {
            let Some((id, label)) = other.split_once('=') else {
                bail!("`--other {other}` must be `id=label`");
            };
            if id.is_empty() || label.is_empty() {
                bail!("`--other {other}` must be `id=label`");
            }
            if !schema::is_option_id(id) {
                bail!("`--other {other}`: `{id}` does not match ^[a-z][a-z0-9-]*$");
            }
            if options.iter().any(|(existing, _)| existing == id) {
                bail!("`--other {other}`: id `{id}` is already an option of {reference}");
            }
            let mut entry = Mapping::new();
            entry.insert(Value::String("id".to_owned()), Value::String(id.to_owned()));
            entry.insert(
                Value::String("label".to_owned()),
                Value::String(label.to_owned()),
            );
            Ok(Answer {
                id_or_text: id.to_owned(),
                added_option: Some(entry),
            })
        }
        _ => bail!("give an option id, --text, --other or --drop, exactly one"),
    }
}

/// Runs `ariane answer`: writes the answer (or drops the question), then
/// offers to plan the tasks it leads to.
///
/// # Errors
///
/// Fails when the reference is not a question, the question is not `open`,
/// the answer given is refused (see [`resolve`]), or a file cannot be read
/// or written.
pub fn run(tree: &Tree, args: &AnswerArgs, here: Option<&NodePath>) -> Result<ExitCode> {
    let item = show::find(tree, &args.reference, here)?;
    if item.kind != Kind::Question {
        bail!(
            "{} is not a question",
            item.reference().unwrap_or_else(|| args.reference.clone())
        );
    }
    let reference = item.reference().unwrap_or_else(|| args.reference.clone());
    let status = item.document.text("status");
    if status != Some("open") {
        bail!(
            "{reference} is `{}`, not open: it was already answered or dropped",
            status.unwrap_or("?")
        );
    }
    let text = std::fs::read_to_string(&item.file)
        .with_context(|| format!("reading {}", item.file.display()))?;
    let document = Document::parse(&text);
    let Header::Present(mut header) = document.header else {
        bail!("{} has no readable front-matter", item.file.display());
    };
    let options: Vec<(String, String)> = header
        .get("options")
        .and_then(Value::as_sequence)
        .map(|entries| {
            entries
                .iter()
                .filter_map(|entry| {
                    let entry = entry.as_mapping()?;
                    Some((
                        entry.get("id")?.as_str()?.to_owned(),
                        entry.get("label")?.as_str()?.to_owned(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();

    let mut outcome: Vec<String> = Vec::new();
    if args.drop {
        item::set_key(
            &mut header,
            "status",
            Some(Value::String("dropped".to_owned())),
        );
    } else {
        let answer = resolve(args, &reference, &options)?;
        if let Some(added) = answer.added_option {
            let mut sequence = header
                .get("options")
                .and_then(Value::as_sequence)
                .cloned()
                .unwrap_or_default();
            sequence.push(Value::Mapping(added));
            item::set_key(&mut header, "options", Some(Value::Sequence(sequence)));
        }
        item::set_key(
            &mut header,
            "status",
            Some(Value::String("answered".to_owned())),
        );
        item::set_key(
            &mut header,
            "answer",
            Some(Value::String(answer.id_or_text)),
        );
        item::set_key(
            &mut header,
            "answered",
            Some(Value::String(closed::today())),
        );
        outcome.extend(args.outcome.iter().cloned());
    }

    let mut body = document.body.clone();
    if let Some(reason) = &args.reason {
        if !body.is_empty() && !body.ends_with('\n') {
            body.push('\n');
        }
        if !body.is_empty() {
            body.push('\n');
        }
        body.push_str("## Réponse\n\n");
        body.push_str(reason.trim());
        body.push('\n');
    }

    let planned = if args.drop {
        Vec::new()
    } else {
        plan_tasks(args)?
    };
    if !planned.is_empty() {
        let effective = tree.configs.effective(&item.node);
        let parent = parent_story(tree, item, &header);
        let question_id = item.id().unwrap_or_default();
        let created = create_tasks(
            tree,
            item,
            question_id,
            &effective,
            parent.as_deref(),
            &planned,
        )?;
        outcome.extend(created);
    }
    if !outcome.is_empty() {
        item::set_key(
            &mut header,
            "outcome",
            Some(Value::Sequence(
                outcome.into_iter().map(Value::String).collect(),
            )),
        );
    }

    std::fs::write(&item.file, item::render(&header, &body)?)
        .with_context(|| format!("writing {}", item.file.display()))?;

    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "reference": reference,
                "status": if args.drop { "dropped" } else { "answered" },
            }))?
        );
    } else if args.drop {
        println!("{reference} dropped");
    } else {
        println!("{reference} answered");
    }
    Ok(ExitCode::SUCCESS)
}

/// The question's `parent`, when it resolves to a story: the tasks planned
/// from the answer are created under it (ADR-0031).
fn parent_story(tree: &Tree, item: &tree::Item, header: &Mapping) -> Option<String> {
    let raw = header.get("parent")?.as_str()?;
    let index = Index::new(tree);
    let target = index
        .resolve(raw, &item.node)
        .filter(|target| target.kind == Kind::Story)?;
    super::short_reference(target, &item.node)
}

/// The titles of the tasks to plan: `--task` (repeated) without asking,
/// nothing with `--no-tasks`, otherwise an interactive prompt on a terminal,
/// and nothing at all off one (an agent asks through its own questionnaire
/// first, then passes `--task` or `--no-tasks`).
///
/// # Errors
///
/// Fails only if reading the prompt's answers from standard input fails.
fn plan_tasks(args: &AnswerArgs) -> Result<Vec<String>> {
    if args.no_tasks {
        return Ok(Vec::new());
    }
    if !args.task.is_empty() {
        return Ok(args.task.clone());
    }
    if !std::io::stdin().is_terminal() {
        return Ok(Vec::new());
    }
    prompt_for_tasks()
}

/// Asks « Créer des tâches à partir de cette réponse ? », then one title per
/// line until a blank one, on standard error so the titles alone could be
/// piped from standard input.
fn prompt_for_tasks() -> Result<Vec<String>> {
    eprint!("Créer des tâches à partir de cette réponse ? [y/N] ");
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    if !matches!(
        line.trim().to_lowercase().as_str(),
        "y" | "yes" | "o" | "oui"
    ) {
        return Ok(Vec::new());
    }
    let mut titles = Vec::new();
    loop {
        eprint!("Titre de la tâche (vide pour arrêter) : ");
        let mut title = String::new();
        if std::io::stdin().lock().read_line(&mut title)? == 0 {
            break;
        }
        let title = title.trim();
        if title.is_empty() {
            break;
        }
        titles.push(title.to_owned());
    }
    Ok(titles)
}

/// The status a newly created task takes: the first of the node's effective
/// workflow whose category is `backlog`, else its first status at all.
fn initial_status(effective: &Effective) -> String {
    effective
        .workflow
        .iter()
        .find(|status| status.category == Category::Backlog)
        .or_else(|| effective.workflow.first())
        .map_or_else(|| "backlog".to_owned(), |status| status.id.clone())
}

/// Creates one task per title of `titles`, in `item`'s node, under `parent`
/// when given, each naming the question's bare `question_id` in its `refs`
/// (both always share `item`'s node); returns their bare ids, to list in the
/// question's `outcome` (ADR-0031).
///
/// # Errors
///
/// Fails when a file cannot be written.
fn create_tasks(
    tree: &Tree,
    item: &tree::Item,
    question_id: &str,
    effective: &Effective,
    parent: Option<&str>,
    titles: &[String],
) -> Result<Vec<String>> {
    let ids = super::next_ids(tree, &item.node, Kind::Task, titles.len());
    let status = initial_status(effective);
    let mut created = Vec::new();
    for (id, title) in ids.iter().zip(titles) {
        let entries = vec![
            ("ariane", Some(Value::from(item::SCHEMA_VERSION))),
            ("node", Some(Value::String(item.node.as_str().to_owned()))),
            ("id", Some(Value::String(id.clone()))),
            ("title", Some(Value::String(title.clone()))),
            ("status", Some(Value::String(status.clone()))),
            (
                "parent",
                parent.map(|parent| Value::String(parent.to_owned())),
            ),
            ("created", Some(Value::String(closed::today()))),
            (
                "refs",
                Some(Value::Sequence(vec![Value::String(question_id.to_owned())])),
            ),
        ];
        let header = super::header(entries);
        super::write_new_item(tree, &item.node, Kind::Task, id, title, header)?;
        created.push(id.clone());
    }
    Ok(created)
}
