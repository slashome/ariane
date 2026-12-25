//! `ariane show`: one item, whole — its header, its body and the items it is
//! linked to.
//!
//! `ariane tasks` lists rows; `show` is the page of one of them. With `--json`
//! it prints the item's `ariane tasks` row, its full header (custom keys
//! included, in file order), its Markdown body and its [`Relations`]: parent,
//! children, dependencies and dependents, each as a row, so an agent or the
//! interface can follow them without a second command. An item with children,
//! such as an epic and its stories, also carries their [`Progress`], and an
//! item whose body points to paths of its node's host repositories carries
//! each [`Resolved`] pointer: the repository it is found in, or why not
//! (ADR-0041).

use std::process::ExitCode;

use anyhow::{Result, bail};
use serde::Serialize;

use crate::cli::ShowArgs;
use crate::estimate::{Basis, Estimate};
use crate::history::History;
use crate::host::{Clones, Resolution, Resolved};
use crate::item::Kind;
use crate::node::Category;
use crate::ready::{Readiness, Reason};
use crate::relations::{self, Relations};
use crate::tasks::{self, Row};
use crate::tree::{Item, NodePath, Tree, parse_reference};

/// One item as printed by `ariane show --json`.
#[derive(Debug, Serialize)]
pub struct Shown<'a> {
    /// The item's `ariane tasks` row, its fields at the top level.
    #[serde(flatten)]
    pub row: Row<'a>,
    /// Every key of the front-matter, in file order; `null` without one.
    pub header: serde_json::Value,
    pub body: &'a str,
    pub relations: Relations<'a>,
    /// How far its children have gone; `null` without children.
    pub progress: Option<Progress>,
    /// The pointers of its body, each with where it leads.
    pub pointers: Vec<Resolved>,
}

/// How far the children of an item have gone, by status category.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    /// Every child.
    pub total: usize,
    /// The children whose status is in the `done` category.
    pub done: usize,
    /// The children whose status is in the `dropped` category, out of the count.
    pub dropped: usize,
}

impl Progress {
    /// Counts the categories of `children`, a question among them ignored:
    /// it is not work, and the parent's progress ignores it (ADR-0031).
    /// `None` when there is no child left.
    fn of(children: &[Row]) -> Option<Progress> {
        let children: Vec<&Row> = children
            .iter()
            .filter(|child| child.kind != Kind::Question)
            .collect();
        let count = |category| {
            children
                .iter()
                .filter(|child| child.category == Some(category))
                .count()
        };
        (!children.is_empty()).then(|| Progress {
            total: children.len(),
            done: count(Category::Done),
            dropped: count(Category::Dropped),
        })
    }
}

/// Builds what `show` prints for `item`, dated by `dates` when given, its
/// pointers looked up in `clones`.
pub fn shown<'a>(
    tree: &'a Tree,
    item: &'a Item,
    dates: Option<&History>,
    clones: &Clones,
) -> Shown<'a> {
    let mut row = tasks::with_readiness(tree, item);
    if let Some(history) = dates {
        tasks::date(tree, item, &mut row, history);
    }
    let relations = relations::of(tree, item);
    Shown {
        progress: Progress::of(&relations.children),
        row,
        header: item
            .document
            .mapping()
            .and_then(|mapping| serde_json::to_value(mapping).ok())
            .unwrap_or(serde_json::Value::Null),
        body: &item.document.body,
        relations,
        pointers: crate::host::pointers_of(tree, item, clones),
    }
}

/// One pointer in words: its target, then where it leads, such as
/// `docs/routes.md → hermes/express (origin/main), file`; a configured branch
/// the clone lacks is named next to the branch read instead.
fn describe_pointer(resolved: &Resolved) -> String {
    let target = &resolved.pointer.target;
    let lead = match &resolved.resolution {
        Resolution::Found {
            repository,
            branch,
            kind,
            missing_branch,
        } => {
            let kind = serde_json::to_value(kind)
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
                .unwrap_or_default();
            let fallback = missing_branch
                .as_ref()
                .map(|wanted| format!(", read instead of {wanted}, which the clone does not have"))
                .unwrap_or_default();
            format!("{repository} ({branch}{fallback}), {kind}")
        }
        Resolution::Missing {
            repositories,
            branches,
        } => {
            let read: Vec<String> = repositories
                .iter()
                .zip(branches)
                .map(|(repository, branch)| format!("{repository} ({branch})"))
                .collect();
            format!("missing from {}", read.join(", "))
        }
        Resolution::Ambiguous { repositories } => {
            format!("ambiguous: in {}", repositories.join(" and "))
        }
        Resolution::Unknown { without_clone } => {
            format!("not checked: no clone of {} here", without_clone.join(", "))
        }
        Resolution::NoRepository => "not checked: the node declares no repository".to_owned(),
    };
    format!("{target} → {lead}")
}

/// An estimate in words: its hours and where they come from, its testing and
/// what remains, such as `16 h, sum of 3 parts, 1 guessed · 8 h of testing
/// by others · 14 h remaining`.
fn describe(estimate: &Estimate) -> String {
    let size = estimate
        .size
        .map_or_else(|| "-".to_owned(), |size| size.to_string());
    let basis = match estimate.basis {
        Basis::Size => format!("size {size}"),
        Basis::Provisional => format!("provisional size {size}"),
        Basis::Default => format!("assumed default size {size}"),
        Basis::Tasks => {
            let parts = match estimate.parts {
                1 => "1 part".to_owned(),
                parts => format!("{parts} parts"),
            };
            match estimate.guessed {
                0 => format!("sum of {parts}"),
                guessed => format!("sum of {parts}, {guessed} guessed"),
            }
        }
    };
    let mut facts = vec![format!("{} h, {basis}", estimate.hours)];
    if estimate.test_hours > 0.0 {
        facts.push(format!(
            "{} h of testing by {}",
            estimate.test_hours,
            estimate.tester.id()
        ));
    }
    if estimate.remaining_hours != estimate.hours {
        facts.push(format!("{} h remaining", estimate.remaining_hours));
    }
    facts.join(" · ")
}

/// Finds the item `raw` names: `<node>#<id>` anywhere, a bare id within
/// `here`, or, outside any node, the one item of the tree with that id.
///
/// # Errors
///
/// Fails, naming the candidates, when the reference is malformed, points to
/// nothing, or is a bare id shared by several nodes.
pub fn find<'a>(tree: &'a Tree, raw: &str, here: Option<&NodePath>) -> Result<&'a Item> {
    let home = NodePath::default();
    let Some((node, id)) = parse_reference(raw, here.unwrap_or(&home)) else {
        bail!("`{raw}` is not a reference: write `<node>#<id>` or a bare id");
    };
    let bare = !raw.contains('#') && here.is_none();
    let found: Vec<&Item> = tree
        .items
        .iter()
        .filter(|item| item.id() == Some(id.as_str()) && (bare || item.node == node))
        .collect();
    match found.as_slice() {
        [item] => Ok(item),
        [] => bail!("no item `{raw}`"),
        several => {
            let references: Vec<String> =
                several.iter().filter_map(|item| item.reference()).collect();
            bail!("`{raw}` is ambiguous: {}", references.join(", "))
        }
    }
}

/// Runs `ariane show`: finds the item and prints it, as text or as JSON.
///
/// # Errors
///
/// Fails when the reference names no single item, or the JSON cannot be
/// serialized.
pub fn run(tree: &Tree, args: &ShowArgs, here: Option<&NodePath>) -> Result<ExitCode> {
    let item = find(tree, &args.reference, here)?;
    let dates = History::read(&tree.root);
    let shown = shown(tree, item, Some(&dates), &Clones::load());
    if args.json {
        println!("{}", serde_json::to_string_pretty(&shown)?);
    } else {
        print_text(&shown);
    }
    Ok(ExitCode::SUCCESS)
}

/// Prints the item as a short header, its relations, then its body.
fn print_text(shown: &Shown) {
    let row = &shown.row;
    let reference = row.reference.as_deref().unwrap_or(&row.path);
    println!("{reference}  {}", row.title.unwrap_or("(untitled)"));
    let facts: Vec<String> = [
        Some(kind_word(row)),
        row.status.map(|status| format!("status {status}")),
        row.priority.map(|priority| format!("priority {priority}")),
        row.size.map(|size| format!("size {size}")),
        row.impact.map(|impact| format!("impact {impact}")),
        row.archived.then(|| "archived".to_owned()),
        row.closed.map(|date| format!("closed {date}")),
        row.closed_approx
            .as_ref()
            .map(|date| format!("closed ~{date} (approximate, from git)")),
    ]
    .into_iter()
    .flatten()
    .collect();
    println!("{}", facts.join(" · "));
    println!("{}", row.path);
    let relations = &shown.relations;
    let list = |rows: &[Row]| {
        rows.iter()
            .map(|row| row.reference.clone().unwrap_or_else(|| row.path.clone()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if !row.roles.is_empty() {
        println!("roles:      {}", row.roles.join(", "));
    }
    if !row.personas.is_empty() {
        println!("personas:   {}", row.personas.join(", "));
    }
    if let Some(release) = &row.effective_release {
        match (release.source, &release.from) {
            (crate::release::Source::Own, _) | (_, None) => {
                println!("release:    {}", release.name)
            }
            (_, Some(from)) => println!("release:    {} (from {from})", release.name),
        }
    }
    if let Some(estimate) = &row.estimate {
        println!("estimate:   {}", describe(estimate));
    }
    if let Some(parent) = &relations.parent {
        println!("parent:     {}", list(std::slice::from_ref(parent)));
    }
    if !relations.children.is_empty() {
        let children: Vec<String> = relations
            .children
            .iter()
            .map(|child| {
                let reference = child
                    .reference
                    .clone()
                    .unwrap_or_else(|| child.path.clone());
                match child.status {
                    Some(status) => format!("{reference} ({status})"),
                    None => reference,
                }
            })
            .collect();
        println!("children:   {}", children.join(", "));
    }
    if let Some(progress) = &shown.progress {
        let dropped = match progress.dropped {
            0 => String::new(),
            dropped => format!(", {dropped} dropped"),
        };
        println!(
            "progress:   {}/{} done{dropped}",
            progress.done,
            progress.total - progress.dropped
        );
    }
    for (label, rows) in [
        ("depends on:", &relations.depends_on),
        ("dependents:", &relations.dependents),
    ] {
        if !rows.is_empty() {
            println!("{label} {}", list(rows));
        }
    }
    if !relations.concurrent.is_empty() {
        let concurrent: Vec<String> = relations
            .concurrent
            .iter()
            .map(|concurrent| {
                let reason = match concurrent.reason {
                    crate::availability::Overlap::Zone => "zone",
                    crate::availability::Overlap::Pair => "pair",
                };
                let reference = concurrent.row.reference.as_deref().unwrap_or("?");
                match concurrent.row.claimed_by {
                    Some(holder) => format!("{reference} ({reason}, held by {holder})"),
                    None => format!("{reference} ({reason})"),
                }
            })
            .collect();
        println!("concurrent: {}", concurrent.join(", "));
    }
    if !relations.unresolved.is_empty() {
        println!("unresolved: {}", relations.unresolved.join(", "));
    }
    if let Some(readiness) = &row.readiness {
        println!("ready:      {}", describe_readiness(readiness));
    }
    for (index, pointer) in shown.pointers.iter().enumerate() {
        let label = if index == 0 { "pointers:" } else { "" };
        println!("{label:<11} {}", describe_pointer(pointer));
    }
    println!("\n{}", shown.body.trim_end());
}

/// Whether the item is ready in words: `yes`, or `no, waits for` each
/// dependency or release not met with why, such as `hermes#T004 (dropped)`.
fn describe_readiness(readiness: &Readiness) -> String {
    if readiness.ready {
        return "yes".to_owned();
    }
    let unmet: Vec<String> = readiness
        .unmet
        .iter()
        .map(|unmet| {
            let reason = match unmet.reason {
                Reason::NotDone => "not done",
                Reason::Dropped => "dropped",
                Reason::OpenQuestion => "open question",
                Reason::Missing => "missing",
                Reason::Cycle => "in a cycle",
                Reason::ReleaseNotDelivered => "release not delivered",
            };
            format!("{} ({reason})", unmet.reference)
        })
        .collect();
    format!("no, waits for {}", unmet.join(", "))
}

/// The item's kind as its JSON word.
fn kind_word(row: &Row) -> String {
    serde_json::to_value(row.kind)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Unit tests of reference lookup and of the JSON shape.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;

    fn sample() -> Tree {
        let repo = Repo::new();
        repo.write(
            "p/stories/S1-s.md",
            "---\nariane: 3\nnode: p\nid: S1\ntitle: S\nstatus: todo\nroles: [member]\npersonas: [\"hermes:dev\"]\nmod: Kept\n---\n# S\n\nBody.\n",
        )
        .write(
            "p/tasks/T1-a.md",
            "---\nariane: 3\nnode: p\nid: T1\ntitle: A\nstatus: todo\nparent: S1\n---\n",
        )
        .write(
            "q/tasks/T1-b.md",
            "---\nariane: 3\nnode: q\nid: T1\ntitle: B\nstatus: todo\n---\n",
        );
        Tree::load(repo.root()).unwrap()
    }

    #[test]
    fn a_split_story_shows_the_sum_of_its_tasks_in_json_and_in_words() {
        let tree = sample();
        let story = find(&tree, "p#S1", None).unwrap();
        let json = serde_json::to_value(shown(&tree, story, None, &Clones::default())).unwrap();
        assert_eq!(json["estimate"]["basis"], "tasks");
        assert_eq!(json["estimate"]["hours"], 12.0);
        assert_eq!(
            json["relations"]["children"][0]["estimate"]["basis"],
            "default"
        );
        let estimate = shown(&tree, story, None, &Clones::default())
            .row
            .estimate
            .unwrap();
        assert_eq!(
            describe(&estimate),
            "12 h, sum of 1 part, 1 guessed · 3 h of testing by owner"
        );
    }

    #[test]
    fn a_reference_is_found_across_nodes_or_within_the_current_one() {
        let tree = sample();
        assert_eq!(find(&tree, "q#T1", None).unwrap().node.as_str(), "q");
        let here = NodePath::new("p");
        assert_eq!(find(&tree, "T1", Some(&here)).unwrap().node.as_str(), "p");
        assert_eq!(find(&tree, "S1", None).unwrap().node.as_str(), "p");
        let ambiguous = find(&tree, "T1", None).unwrap_err().to_string();
        assert!(
            ambiguous.contains("p#T1") && ambiguous.contains("q#T1"),
            "{ambiguous}"
        );
        assert!(find(&tree, "p#T9", None).is_err());
        assert!(find(&tree, "p#9", None).is_err());
    }

    #[test]
    fn an_epic_lists_its_stories_and_how_far_they_have_gone() {
        let repo = Repo::new();
        repo.write(
            "p/epics/E1-e.md",
            "---\nariane: 3\nnode: p\nid: E1\ntitle: E\nstatus: todo\n---\n",
        );
        for (id, status) in [("S1", "done"), ("S2", "todo"), ("S3", "dropped")] {
            repo.write(
                &format!("p/stories/{id}-s.md"),
                &format!("---\nariane: 3\nnode: p\nid: {id}\ntitle: S\nstatus: {status}\nparent: E1\n---\n"),
            );
        }
        repo.write(
            "p/questions/Q1-q.md",
            "---\nariane: 3\nnode: p\nid: Q1\ntitle: Q\nstatus: open\nasked_to: [slashome]\nparent: E1\n---\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        let epic = shown(
            &tree,
            find(&tree, "p#E1", None).unwrap(),
            None,
            &Clones::default(),
        );
        assert_eq!(epic.row.kind, crate::item::Kind::Epic);
        assert_eq!(epic.relations.children.len(), 4);
        assert_eq!(
            epic.progress,
            Some(Progress {
                total: 3,
                done: 1,
                dropped: 1
            })
        );
        let story = shown(
            &tree,
            find(&tree, "p#S2", None).unwrap(),
            None,
            &Clones::default(),
        );
        assert_eq!(story.progress, None);
    }

    #[test]
    fn the_json_carries_the_row_the_whole_header_the_body_and_the_relations() {
        let tree = sample();
        let story = find(&tree, "p#S1", None).unwrap();
        let json = serde_json::to_value(shown(&tree, story, None, &Clones::default())).unwrap();
        assert_eq!(json["reference"], "p#S1");
        assert_eq!(json["kind"], "story");
        assert_eq!(json["header"]["mod"], "Kept");
        assert_eq!(json["personas"], serde_json::json!(["hermes:dev"]));
        assert_eq!(json["roles"], serde_json::json!(["member"]));
        assert_eq!(json["body"], "# S\n\nBody.\n");
        assert_eq!(json["relations"]["children"][0]["reference"], "p#T1");
        assert_eq!(json["relations"]["dependents"], serde_json::json!([]));
        assert_eq!(json["ready"], true);
        assert_eq!(json["unmet"], serde_json::json!([]));
    }

    #[test]
    fn readiness_reads_in_words() {
        let ready = Readiness {
            ready: true,
            unmet: Vec::new(),
        };
        assert_eq!(describe_readiness(&ready), "yes");
        let held = Readiness {
            ready: false,
            unmet: vec![
                crate::ready::Unmet {
                    reference: "hermes#T004".to_owned(),
                    reason: Reason::Dropped,
                },
                crate::ready::Unmet {
                    reference: "hermes@1.0".to_owned(),
                    reason: Reason::ReleaseNotDelivered,
                },
            ],
        };
        assert_eq!(
            describe_readiness(&held),
            "no, waits for hermes#T004 (dropped), hermes@1.0 (release not delivered)"
        );
    }
}
