//! `ariane claim`, `ariane next` and `ariane unclaim`: taking a task and
//! giving it back (SPEC.md §1.3 *Claims and concurrency*, ADR-0042 §4, §5).
//!
//! A claim writes `claimed_by` and the first status of the `in_progress`
//! category without a stage into the task's header; a release removes
//! `claimed_by` and, for a task in progress, writes the first status of the
//! `todo` category. Both are published by [`lock`]: the task's file alone,
//! committed and pushed to the content repository's default branch, so that
//! the push is the lock. Availability is decided after a fetch, on what
//! everyone sees, by [`crate::availability`]; a push refused because someone
//! pushed first reads the tree again and decides again.
//!
//! A refusal exits `1` with its reason; `next` with nothing to hand out
//! exits `2`.

pub mod lock;

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use serde_json::json;
use yaml_serde::{Mapping, Value};

use crate::availability::{Availability, Claims, Overlap, State};
use crate::claimant::Claimant;
use crate::cli::{ClaimArgs, NextArgs, UnclaimArgs};
use crate::closed;
use crate::item::{self, Document, Header, Kind};
use crate::node::{Category, Status};
use crate::ready::{Readiness, Resolver};
use crate::status::history::{self, Mark};
use crate::tasks;
use crate::tree::{Item, NodePath, Tree};

use lock::{Clone, Pushed};

/// How many times a claim reads the tree again after losing a push, before
/// giving up.
const ATTEMPTS: usize = 10;

/// The keys of waiting, which a claim removes.
const WAITING_KEYS: [&str; 3] = ["waiting_for", "waiting_on", "waiting_since"];

/// A command refused for a reason the caller can act on: it exits `1`.
#[derive(Debug)]
pub struct Refusal {
    /// The reason, in words.
    message: String,
}

impl Refusal {
    /// A refusal saying `message`.
    pub fn new(message: impl Into<String>) -> Refusal {
        Refusal {
            message: message.into(),
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for Refusal {}

/// How a claim takes its task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Taking {
    /// An available task, or a waiting or blocked one nobody held.
    New,
    /// A waiting or blocked task the caller already held.
    Resumed,
    /// A waiting or blocked task someone else held, named.
    TakenOver(String),
}

/// What claiming `item` for `claimant` comes to: how it is taken, or why it
/// is refused (ADR-0042 §5).
///
/// # Errors
///
/// Fails with a [`Refusal`] giving the reason of ADR-0042 §3.
pub fn decide<'t>(
    tree: &'t Tree,
    claims: &Claims<'t, '_>,
    item: &'t Item,
    claimant: &Claimant,
) -> Result<Taking> {
    let reference = reference(item);
    if item.kind != Kind::Task {
        bail!(Refusal::new(format!(
            "{reference} is not a task: only a task is claimed"
        )));
    }
    let Some(availability) = claims.availability(item) else {
        bail!(Refusal::new(format!("{reference} is not a task")));
    };
    let holder = item.document.text("claimed_by");
    let category = category(tree, item);
    let resumable = matches!(category, Some(Category::Waiting | Category::Blocked));
    if availability.availability == State::Available {
        return Ok(Taking::New);
    }
    if resumable {
        if !claims.is_ready(item) {
            bail!(Refusal::new(not_ready(tree, item)));
        }
        let concurrent = claims.concurrent_with(item);
        if !concurrent.is_empty() {
            bail!(Refusal::new(concurrent_message(
                &reference,
                &Availability {
                    availability: State::Concurrent,
                    concurrent_with: concurrent,
                }
            )));
        }
        let me = claimant.to_string();
        return Ok(match holder {
            None => Taking::New,
            Some(holder) if holder == me => Taking::Resumed,
            Some(holder) => Taking::TakenOver(holder.to_owned()),
        });
    }
    bail!(Refusal::new(explain(tree, item, &availability, claimant)))
}

/// Why `item` cannot be claimed by `claimant`, in words.
fn explain(tree: &Tree, item: &Item, availability: &Availability, claimant: &Claimant) -> String {
    let reference = reference(item);
    let status = item.document.text("status").unwrap_or("no status");
    match availability.availability {
        State::Closed => format!("{reference} is closed ({status})"),
        State::Claimed => match item.document.text("claimed_by") {
            Some(holder) if holder == claimant.to_string() => {
                format!("{reference} is already yours ({holder}, {status})")
            }
            Some(holder) => format!(
                "{reference} is already taken by {holder} ({status}); only `ariane unclaim {reference} --force` frees it"
            ),
            None => format!("{reference} is already taken"),
        },
        State::InProgress => format!(
            "{reference} is in progress ({status}) without a holder named: someone is on it"
        ),
        State::NotOpen => format!("{reference} is {status}: not open to a claim"),
        State::NotReady => not_ready(tree, item),
        State::Concurrent => concurrent_message(&reference, availability),
        State::Available => format!("{reference} is available"),
    }
}

/// `item` is not ready, with what it waits for.
fn not_ready(tree: &Tree, item: &Item) -> String {
    let unmet = Resolver::new(tree)
        .readiness(item)
        .map(|readiness: Readiness| {
            readiness
                .unmet
                .iter()
                .map(|unmet| {
                    let reason = serde_json::to_value(unmet.reason)
                        .ok()
                        .and_then(|value| value.as_str().map(str::to_owned))
                        .unwrap_or_default();
                    format!("{} ({})", unmet.reference, reason.replace('_', " "))
                })
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    format!("{} is not ready: it waits for {unmet}", reference(item))
}

/// `reference` is concurrent with the held tasks `availability` names.
fn concurrent_message(reference: &str, availability: &Availability) -> String {
    let with: Vec<String> = availability
        .concurrent_with
        .iter()
        .map(|concurrence| {
            let reason = match concurrence.reason {
                Overlap::Zone => "zones overlap",
                Overlap::Pair => "excludes",
            };
            format!("{} ({reason})", concurrence.reference)
        })
        .collect();
    format!(
        "{reference} must not run while these held tasks are: {}",
        with.join(", ")
    )
}

/// `<node>#<id>` of `item`, or its path when it has no valid id.
fn reference(item: &Item) -> String {
    item.reference()
        .unwrap_or_else(|| item.relative.display().to_string())
}

/// The category of `item`'s status in its node's workflow.
fn category(tree: &Tree, item: &Item) -> Option<Category> {
    tree.configs
        .category(&item.node, item.document.text("status")?)
}

/// The first status of `category` in the effective workflow of `node`,
/// outside any stage.
///
/// # Errors
///
/// Fails with a [`Refusal`] naming the node when its workflow has none.
fn first_status(tree: &Tree, node: &NodePath, category: Category) -> Result<String> {
    let effective = tree.configs.effective(node);
    effective
        .workflow
        .iter()
        .find(|status: &&Status| status.category == category && status.stage.is_none())
        .map(|status| status.id.clone())
        .ok_or_else(|| {
            anyhow::Error::new(Refusal::new(format!(
                "the workflow of {} has no status of the `{}` category without a stage",
                if node.is_home() {
                    "the home node"
                } else {
                    node.as_str()
                },
                category.id()
            )))
        })
}

/// Refuses a person who is not declared under the `[people]` of `node`.
fn refuse_undeclared(tree: &Tree, node: &NodePath, claimant: &Claimant) -> Result<()> {
    if let Claimant::Person(handle) = claimant
        && !tree.configs.effective(node).people.contains_key(handle)
    {
        bail!(Refusal::new(format!(
            "{handle} is not declared under the [people] of {}: `ariane people add {} {handle} --name <name>` first",
            node.as_str(),
            node.as_str()
        )));
    }
    Ok(())
}

/// The text of `item`'s file once `change` has edited its header, the
/// closing date settled after a change of status (ADR-0027) and the line of
/// the change appended to its `history` (ADR-0045).
fn rewrite(tree: &Tree, item: &Item, change: impl FnOnce(&mut Mapping)) -> Result<String> {
    let text = std::fs::read_to_string(&item.file)
        .with_context(|| format!("reading {}", item.relative.display()))?;
    let document = Document::parse(&text);
    let Header::Present(mut header) = document.header else {
        bail!(Refusal::new(format!(
            "{} has no readable header: run `ariane doctor`",
            item.relative.display()
        )));
    };
    let before = category(tree, item);
    let mark = Mark::of(&header, item.kind);
    change(&mut header);
    let after = header
        .get("status")
        .and_then(Value::as_str)
        .and_then(|status| tree.configs.category(&item.node, status));
    if closed::applies_to(item.kind) {
        closed::settle(&mut header, before, after, &closed::today());
    }
    if item.kind == Kind::Task {
        settle(&mut header, after);
    }
    history::record(&mut header, item.kind, &mark, &history::now());
    item::render(&header, &document.body)
}

/// Applies the rule of SPEC.md §1.3 *Holder* to a task's `header` after a
/// change of status into the category `after`: a category where a claim does
/// not last ([`Category::keeps_claim`]) removes `claimed_by`, any other keeps
/// it, and an unknown category leaves the header alone. Every writer of a
/// task's status calls it, as it calls [`closed::settle`]; the change is never
/// committed by them.
pub fn settle(header: &mut Mapping, after: Option<Category>) {
    if after.is_some_and(|category| !category.keeps_claim()) {
        item::set_key(header, "claimed_by", None);
    }
}

/// The header of a claimed task: its holder, its status, no waiting keys.
fn claimed_header(header: &mut Mapping, holder: &str, status: &str) {
    item::set_key(header, "status", Some(Value::String(status.to_owned())));
    for key in WAITING_KEYS {
        item::set_key(header, key, None);
    }
    item::set_key(header, "claimed_by", Some(Value::String(holder.to_owned())));
}

/// The commit message of a claim (SPEC.md §1.3).
fn claim_message(reference: &str, holder: &str, taking: &Taking) -> String {
    match taking {
        Taking::TakenOver(former) => {
            format!("Claim {reference} for {holder} (taken over from {former})")
        }
        _ => format!("Claim {reference} for {holder}"),
    }
}

/// A claim that was pushed.
struct Claimed {
    /// The task's reference.
    reference: String,
    /// The task's file, from the repository's root.
    relative: PathBuf,
    /// How it was taken.
    taking: Taking,
}

/// Claims the task `raw` names, for `claimant`, in the clone at `root`.
///
/// # Errors
///
/// Fails with a [`Refusal`] when the task cannot be claimed, or when git
/// fails.
fn claim_one(
    root: &Path,
    clone: &Clone,
    raw: &str,
    here: Option<&NodePath>,
    claimant: &Claimant,
) -> Result<Claimed> {
    let holder = claimant.to_string();
    for _ in 0..ATTEMPTS {
        let first = Tree::load(root)?;
        let relative = crate::show::find(&first, raw, here)?.relative.clone();
        clone.refuse_dirty(&relative)?;
        clone.sync()?;
        let tree = Tree::load(root)?;
        let item = crate::show::find(&tree, raw, here)?;
        refuse_undeclared(&tree, &item.node, claimant)?;
        let ready = Resolver::new(&tree);
        let claims = Claims::new(&tree, &ready);
        let taking = decide(&tree, &claims, item, claimant)?;
        let status = first_status(&tree, &item.node, Category::InProgress)?;
        let text = rewrite(&tree, item, |header| {
            claimed_header(header, &holder, &status)
        })?;
        let reference = reference(item);
        let message = claim_message(&reference, &holder, &taking);
        if clone.publish(&item.relative, &text, &message)? == Pushed::Done {
            return Ok(Claimed {
                reference,
                relative: item.relative.clone(),
                taking,
            });
        }
    }
    bail!("lost the race for `{raw}` {ATTEMPTS} times in a row: try again")
}

/// Focuses the agent `claimant` on `reference` (ADR-0039), as `ariane focus`
/// does; a person has no focus.
fn focus(root: &Path, claimant: &Claimant, reference: &str) -> Result<()> {
    let Claimant::Agent { session, agent } = claimant else {
        return Ok(());
    };
    let tree = Tree::load(root)?;
    let key = crate::focus::key(session, agent.as_deref());
    crate::focus::attach(&tree, &key, reference, &crate::focus::file())?;
    Ok(())
}

/// Prints a claim that was pushed, and focuses the agent on it.
fn report(root: &Path, claimant: &Claimant, claimed: &Claimed, json: bool) -> Result<ExitCode> {
    focus(root, claimant, &claimed.reference)?;
    let tree = Tree::load(root)?;
    let item = tree
        .items
        .iter()
        .find(|item| item.relative == claimed.relative)
        .context("the claimed task vanished after its push")?;
    let row = tasks::with_readiness(&tree, item);
    let (resumed, former) = match &claimed.taking {
        Taking::New => (false, None),
        Taking::Resumed => (true, None),
        Taking::TakenOver(former) => (false, Some(former.as_str())),
    };
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "claimed": row,
                "resumed": resumed,
                "taken_over_from": former,
            }))?
        );
    } else {
        let how = match &claimed.taking {
            Taking::New => String::new(),
            Taking::Resumed => " (resumed)".to_owned(),
            Taking::TakenOver(former) => format!(" (taken over from {former})"),
        };
        println!(
            "claimed {}  {}  for {claimant}{how}",
            claimed.reference,
            row.title.unwrap_or_default()
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// Turns a [`Refusal`] into exit code `1`, printing it on stderr, and with
/// `json` the task's row and the reason on stdout; any other error goes on.
fn refused(
    result: Result<ExitCode>,
    json: bool,
    root: &Path,
    raw: Option<&str>,
    here: Option<&NodePath>,
) -> Result<ExitCode> {
    let error = match result {
        Ok(code) => return Ok(code),
        Err(error) => error,
    };
    let Some(refusal) = error.downcast_ref::<Refusal>() else {
        return Err(error);
    };
    eprintln!("ariane: refused: {refusal}");
    if json {
        let tree = Tree::load(root)?;
        let row = raw
            .and_then(|raw| crate::show::find(&tree, raw, here).ok())
            .map(|item| tasks::with_readiness(&tree, item));
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "refused": refusal.message, "task": row }))?
        );
    }
    Ok(ExitCode::from(1))
}

/// Runs `ariane claim`.
///
/// # Errors
///
/// Fails when no claimant can be named, or git or the tree cannot be read;
/// a refusal is an exit code, not an error.
pub fn run_claim(
    root: &Path,
    flag: Option<&str>,
    args: &ClaimArgs,
    here: Option<&NodePath>,
) -> Result<ExitCode> {
    let (claimant, _) = crate::claimant::current(flag)?;
    let outcome = (|| -> Result<ExitCode> {
        let clone = Clone::open(root)?;
        let claimed = claim_one(root, &clone, &args.reference, here, &claimant)?;
        report(root, &claimant, &claimed, args.json)
    })();
    refused(outcome, args.json, root, Some(&args.reference), here)
}

/// The first task of `scope` that `next` may hand out: of the `todo`
/// category and available, in the forecast's order.
fn first_available<'t>(tree: &'t Tree, scope: &NodePath) -> Option<&'t Item> {
    let ready = Resolver::new(tree);
    let claims = Claims::new(tree, &ready);
    crate::forecast::task_order(tree, scope)
        .into_iter()
        .filter(|item| !item.archived)
        .filter(|item| category(tree, item) == Some(Category::Todo))
        .find(|item| {
            claims
                .availability(item)
                .is_some_and(|availability| availability.availability == State::Available)
        })
}

/// Says that nothing is available in `scope`, and exits `2`.
fn nothing(scope: &NodePath, json: bool) -> ExitCode {
    let place = if scope.is_home() {
        "the tree".to_owned()
    } else {
        scope.as_str().to_owned()
    };
    eprintln!("ariane: no available task of the `todo` category in {place}");
    if json {
        println!("null");
    }
    ExitCode::from(2)
}

/// Runs `ariane next`: prints the first available task of `scope`, or, with
/// `--claim`, claims it, moving on to the next one after a lost race.
///
/// # Errors
///
/// Fails when no claimant can be named for `--claim`, or git or the tree
/// cannot be read.
pub fn run_next(
    root: &Path,
    tree: &Tree,
    flag: Option<&str>,
    args: &NextArgs,
    scope: Option<&NodePath>,
) -> Result<ExitCode> {
    let scope = scope.cloned().unwrap_or_default();
    if !args.claim {
        let Some(item) = first_available(tree, &scope) else {
            return Ok(nothing(&scope, args.json));
        };
        let row = tasks::with_readiness(tree, item);
        if args.json {
            println!("{}", serde_json::to_string_pretty(&row)?);
        } else {
            println!("{}  {}", reference(item), row.title.unwrap_or_default());
        }
        return Ok(ExitCode::SUCCESS);
    }
    let (claimant, _) = crate::claimant::current(flag)?;
    let outcome = (|| -> Result<ExitCode> {
        let clone = Clone::open(root)?;
        for _ in 0..ATTEMPTS {
            clone.sync()?;
            let tree = Tree::load(root)?;
            let Some(item) = first_available(&tree, &scope) else {
                return Ok(nothing(&scope, args.json));
            };
            let raw = reference(item);
            match claim_one(root, &clone, &raw, None, &claimant) {
                Ok(claimed) => return report(root, &claimant, &claimed, args.json),
                Err(error) if error.downcast_ref::<Refusal>().is_some() => {
                    if is_taken(root, &raw)? {
                        continue;
                    }
                    return Err(error);
                }
                Err(error) => return Err(error),
            }
        }
        bail!("lost the race {ATTEMPTS} times in a row: try again")
    })();
    refused(outcome, args.json, root, None, None)
}

/// Tells whether the task `raw` is no longer available on the clone at
/// `root`, as after someone else claimed it first.
fn is_taken(root: &Path, raw: &str) -> Result<bool> {
    let tree = Tree::load(root)?;
    let item = crate::show::find(&tree, raw, None)?;
    let ready = Resolver::new(&tree);
    let claims = Claims::new(&tree, &ready);
    Ok(claims
        .availability(item)
        .is_some_and(|availability| availability.availability != State::Available))
}

/// The holder of a task is not the one the caller saw: the interface's
/// *Unclaim* names the holder it showed, and refuses to release another's
/// claim (ADR-0012, amended).
#[derive(Debug)]
pub struct HolderChanged {
    /// The task's reference.
    pub reference: String,
    /// Its holder now; `None` when nobody holds it any more.
    pub current: Option<String>,
}

impl fmt::Display for HolderChanged {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.current {
            Some(holder) => write!(formatter, "{} is now held by {holder}", self.reference),
            None => write!(formatter, "{} is no longer claimed", self.reference),
        }
    }
}

impl std::error::Error for HolderChanged {}

/// Who may release a claim.
#[derive(Debug, Clone, Copy)]
pub enum Releaser<'a> {
    /// Only the holder, `ariane unclaim` without `--force`.
    Holder(&'a Claimant),
    /// Anyone, `ariane unclaim --force`.
    Anyone,
    /// Anyone, if the holder is still the one named: the interface's
    /// *Unclaim*, which is `--force` on what the owner saw.
    Expecting(&'a str),
}

/// A claim released and pushed.
#[derive(Debug)]
pub struct Unclaimed {
    /// The task's reference.
    pub reference: String,
    /// Who held it.
    pub holder: String,
}

/// Releases the claim on the task `raw` names, in the clone at `root`, for
/// `releaser`: removes `claimed_by` and, for a task in progress, writes the
/// first status of the `todo` category, then commits that file alone and
/// pushes it (ADR-0042 §5, §6). `ariane unclaim` and the interface's
/// *Unclaim* both run it, each on a clone it opened.
///
/// # Errors
///
/// Fails with a [`Refusal`] when the task is not claimed, is held by another
/// than [`Releaser::Holder`], or its file has uncommitted changes; with
/// [`HolderChanged`] when the holder is not the one [`Releaser::Expecting`]
/// names; or when git fails, the push included.
pub fn unclaim(
    root: &Path,
    clone: &Clone<'_>,
    raw: &str,
    here: Option<&NodePath>,
    releaser: Releaser<'_>,
) -> Result<Unclaimed> {
    for _ in 0..ATTEMPTS {
        let first = Tree::load(root)?;
        let relative = crate::show::find(&first, raw, here)?.relative.clone();
        clone.refuse_dirty(&relative)?;
        clone.sync()?;
        let tree = Tree::load(root)?;
        let item = crate::show::find(&tree, raw, here)?;
        let reference = reference(item);
        let current = item.document.text("claimed_by").map(str::to_owned);
        if let Releaser::Expecting(expected) = releaser
            && current.as_deref() != Some(expected)
        {
            bail!(HolderChanged { reference, current });
        }
        let Some(holder) = current else {
            bail!(Refusal::new(format!("{reference} is not claimed")));
        };
        if let Releaser::Holder(claimant) = releaser
            && claimant.to_string() != holder
        {
            bail!(Refusal::new(format!(
                "{reference} is held by {holder}, not by {claimant}: `ariane unclaim {reference} --force` releases it"
            )));
        }
        let status = if category(&tree, item) == Some(Category::InProgress) {
            Some(first_status(&tree, &item.node, Category::Todo)?)
        } else {
            None
        };
        let text = rewrite(&tree, item, |header| {
            if let Some(status) = status {
                item::set_key(header, "status", Some(Value::String(status)));
            }
            item::set_key(header, "claimed_by", None);
        })?;
        let message = format!("Unclaim {reference} (held by {holder})");
        if clone.publish(&item.relative, &text, &message)? == Pushed::Done {
            return Ok(Unclaimed { reference, holder });
        }
    }
    bail!("lost the race for `{raw}` {ATTEMPTS} times in a row: try again")
}

/// Runs `ariane unclaim`: releases the caller's claim, or with `--force`
/// anyone's.
///
/// # Errors
///
/// Fails when no claimant can be named without `--force`, or git or the
/// tree cannot be read; a refusal is an exit code, not an error.
pub fn run_unclaim(
    root: &Path,
    flag: Option<&str>,
    args: &UnclaimArgs,
    here: Option<&NodePath>,
) -> Result<ExitCode> {
    let claimant = if args.force {
        None
    } else {
        Some(crate::claimant::current(flag)?.0)
    };
    let outcome = (|| -> Result<ExitCode> {
        let clone = Clone::open(root)?;
        let releaser = claimant.as_ref().map_or(Releaser::Anyone, Releaser::Holder);
        let unclaimed = unclaim(root, &clone, &args.reference, here, releaser)?;
        let tree = Tree::load(root)?;
        let item = crate::show::find(&tree, &unclaimed.reference, None)?;
        let row = tasks::with_readiness(&tree, item);
        let holder = &unclaimed.holder;
        if args.json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({ "unclaimed": row, "held_by": holder }))?
            );
        } else {
            println!(
                "unclaimed {}  {}  (held by {holder}, now {})",
                unclaimed.reference,
                row.title.unwrap_or_default(),
                row.status.unwrap_or_default()
            );
        }
        Ok(ExitCode::SUCCESS)
    })();
    refused(outcome, args.json, root, Some(&args.reference), here)
}

/// Unit tests of what a claim decides and writes, without git.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;

    fn task(id: &str, extra: &str) -> String {
        format!("---\nariane: 3\nnode: p\nid: {id}\ntitle: {id}\nstatus: todo\n{extra}---\nBody\n")
    }

    fn repo() -> Repo {
        let repo = Repo::new();
        repo.write(
            "p/node.toml",
            "[people.daedalus]\nname = \"D\"\n[people.icarus]\nname = \"I\"\n",
        );
        repo
    }

    fn decided(repo: &Repo, reference: &str, claimant: &str) -> Result<Taking> {
        let tree = Tree::load(repo.root()).unwrap();
        let ready = Resolver::new(&tree);
        let claims = Claims::new(&tree, &ready);
        let item = crate::show::find(&tree, reference, None).unwrap();
        decide(&tree, &claims, item, &Claimant::parse(claimant).unwrap())
    }

    fn refusal(repo: &Repo, reference: &str, claimant: &str) -> String {
        let error = decided(repo, reference, claimant).unwrap_err();
        assert!(error.downcast_ref::<Refusal>().is_some(), "{error:#}");
        error.to_string()
    }

    #[test]
    fn a_status_change_ends_a_claim_only_where_it_does_not_last() {
        for category in Category::ALL {
            let mut header = Mapping::new();
            item::set_key(&mut header, "claimed_by", Some(Value::from("agent:s1")));
            settle(&mut header, Some(category));
            assert_eq!(
                header.contains_key("claimed_by"),
                category.keeps_claim(),
                "{}",
                category.id()
            );
        }
        let mut header = Mapping::new();
        item::set_key(&mut header, "claimed_by", Some(Value::from("agent:s1")));
        settle(&mut header, None);
        assert!(header.contains_key("claimed_by"));
        assert!(
            Category::ALL
                .into_iter()
                .filter(|category| category.keeps_claim())
                .eq([Category::InProgress, Category::Waiting, Category::Blocked])
        );
    }

    #[test]
    fn an_available_task_is_taken_and_a_held_one_refused_with_its_holder() {
        let repo = repo();
        repo.write("p/tasks/T1-a.md", &task("T1", ""))
            .write(
                "p/tasks/T2-a.md",
                &task("T2", "claimed_by: icarus\n").replace("todo", "in_progress"),
            )
            .write(
                "p/tasks/T3-a.md",
                &task("T3", "").replace("todo", "in_progress"),
            );
        assert_eq!(decided(&repo, "p#T1", "daedalus").unwrap(), Taking::New);
        assert!(refusal(&repo, "p#T2", "daedalus").contains("already taken by icarus"));
        assert!(refusal(&repo, "p#T2", "icarus").contains("already yours"));
        assert!(refusal(&repo, "p#T3", "daedalus").contains("without a holder"));
    }

    #[test]
    fn a_task_not_ready_or_concurrent_is_refused_with_what_holds_it() {
        let repo = repo();
        repo.write("p/tasks/T1-a.md", &task("T1", "depends_on: [T2, Q1]\n"))
            .write("p/tasks/T2-a.md", &task("T2", "touches: [src]\n"))
            .write(
                "p/tasks/T3-a.md",
                &task("T3", "touches: [src/a]\nclaimed_by: icarus\n")
                    .replace("todo", "in_progress"),
            )
            .write(
                "p/questions/Q1-q.md",
                "---\nariane: 3\nnode: p\nid: Q1\ntitle: Q\nstatus: open\n---\n",
            );
        let not_ready = refusal(&repo, "p#T1", "daedalus");
        assert!(not_ready.contains("p#T2 (not done)"), "{not_ready}");
        assert!(not_ready.contains("p#Q1 (open question)"), "{not_ready}");
        assert!(refusal(&repo, "p#T2", "daedalus").contains("p#T3 (zones overlap)"));
    }

    #[test]
    fn a_waiting_or_blocked_task_is_resumed_taken_over_or_taken() {
        let repo = repo();
        let waiting = |holder: &str| {
            task(
                "T0",
                &format!("waiting_for: [icarus]\nwaiting_on: review\n{holder}"),
            )
            .replace("todo", "waiting")
        };
        repo.write(
            "p/tasks/T1-a.md",
            &waiting("claimed_by: daedalus\n").replace("T0", "T1"),
        )
        .write(
            "p/tasks/T2-a.md",
            &waiting("claimed_by: agent:s1/a1\n").replace("T0", "T2"),
        )
        .write(
            "p/tasks/T3-a.md",
            &waiting("")
                .replace("T0", "T3")
                .replace("waiting", "blocked"),
        );
        assert_eq!(decided(&repo, "p#T1", "daedalus").unwrap(), Taking::Resumed);
        assert_eq!(
            decided(&repo, "p#T2", "daedalus").unwrap(),
            Taking::TakenOver("agent:s1/a1".to_owned())
        );
        assert_eq!(decided(&repo, "p#T3", "daedalus").unwrap(), Taking::New);
    }

    #[test]
    fn a_waiting_task_is_not_taken_over_when_not_ready_or_concurrent_with_another() {
        let repo = repo();
        repo.write(
            "p/tasks/T1-a.md",
            &task(
                "T1",
                "waiting_for: [icarus]\ntouches: [src]\nclaimed_by: icarus\n",
            )
            .replace("todo", "waiting"),
        )
        .write(
            "p/tasks/T2-a.md",
            &task("T2", "touches: [src/x]\n").replace("todo", "in_progress"),
        )
        .write(
            "p/tasks/T3-a.md",
            &task("T3", "waiting_for: [icarus]\ndepends_on: [T2]\n").replace("todo", "waiting"),
        );
        assert!(refusal(&repo, "p#T1", "daedalus").contains("p#T2 (zones overlap)"));
        assert!(refusal(&repo, "p#T3", "daedalus").contains("not ready"));
    }

    #[test]
    fn a_claimed_header_takes_the_first_unstaged_in_progress_status_and_drops_waiting() {
        let repo = repo();
        repo.write(
            "p/node.toml",
            "[people.daedalus]\nname = \"D\"\n[[workflow]]\nid = \"a-faire\"\nlabel = \"A faire\"\ncategory = \"todo\"\n[[workflow]]\nid = \"en-test\"\nlabel = \"En test\"\ncategory = \"in_progress\"\nstage = \"testing\"\n[[workflow]]\nid = \"en-cours\"\nlabel = \"En cours\"\ncategory = \"in_progress\"\n[[workflow]]\nid = \"attente\"\nlabel = \"Attente\"\ncategory = \"waiting\"\n[[workflow]]\nid = \"fait\"\nlabel = \"Fait\"\ncategory = \"done\"\n",
        )
        .write(
            "p/tasks/T1-a.md",
            &task("T1", "waiting_for: [daedalus]\nwaiting_on: review\nwaiting_since: 2026-12-01\n")
                .replace("todo", "attente"),
        );
        let tree = Tree::load(repo.root()).unwrap();
        let item = crate::show::find(&tree, "p#T1", None).unwrap();
        let status = first_status(&tree, &item.node, Category::InProgress).unwrap();
        assert_eq!(status, "en-cours");
        assert_eq!(
            first_status(&tree, &item.node, Category::Todo).unwrap(),
            "a-faire"
        );
        assert!(first_status(&tree, &item.node, Category::Backlog).is_err());
        let text = rewrite(&tree, item, |header| {
            claimed_header(header, "agent:s1", &status)
        })
        .unwrap();
        let line = Document::parse(&text).texts("history")[0].to_owned();
        assert_eq!(
            text,
            format!(
                "---\nariane: 3\nnode: p\nid: T1\ntitle: T1\nstatus: en-cours\nhistory:\n- {line}\nclaimed_by: agent:s1\n---\nBody\n"
            )
        );
        let line = history::Line::parse(&line).unwrap();
        assert_eq!(
            (line.status.as_str(), line.holder.as_deref(), line.deduced),
            ("en-cours", Some("agent:s1"), false)
        );
    }

    #[test]
    fn a_person_must_be_declared_where_the_task_lives() {
        let repo = repo();
        repo.write("p/tasks/T1-a.md", &task("T1", ""));
        let tree = Tree::load(repo.root()).unwrap();
        let node = NodePath::new("p");
        refuse_undeclared(&tree, &node, &Claimant::Person("daedalus".to_owned())).unwrap();
        refuse_undeclared(&tree, &node, &Claimant::parse("agent:s1").unwrap()).unwrap();
        assert!(refuse_undeclared(&tree, &node, &Claimant::Person("minos".to_owned())).is_err());
    }

    #[test]
    fn the_commit_messages_name_the_holder_and_the_former_one() {
        assert_eq!(
            claim_message("p#T1", "daedalus", &Taking::New),
            "Claim p#T1 for daedalus"
        );
        assert_eq!(
            claim_message(
                "p#T1",
                "daedalus",
                &Taking::TakenOver("agent:s1".to_owned())
            ),
            "Claim p#T1 for daedalus (taken over from agent:s1)"
        );
    }
}
