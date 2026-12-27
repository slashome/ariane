//! One status change, planned before anything is written (SPEC.md §1.3).
//!
//! [`plan`] takes the items to move and the status each moves to, applies to
//! each header the rules every writer of a status owes ([`super::settle`]),
//! and, when a task, a story or an epic enters the `dropped` category, asks
//! what becomes of its **dependents** (§1.3 *Dropping*, ADR-0042 §4 bis): the
//! work whose own `depends_on` names it, which the [`Answers`] settle one by
//! one or all at once. `remove` takes the dropped item out of that
//! `depends_on`, `drop` drops the dependent too and asks the same of its own
//! dependents, `keep` leaves the dependency unmet. A story or an epic stands
//! for the tasks that inherit its `depends_on`, which the question lists
//! beside it. A dependent left without an answer refuses the whole plan:
//! [`Plan::write`] is only reached with every answer in.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use yaml_serde::{Mapping, Value};

use super::history::{self, Mark};
use crate::item::{self, Document, Header, Kind};
use crate::node::Category;
use crate::ready::Resolver;
use crate::relations::Index;
use crate::tree::{Item, NodePath, Tree};

/// What becomes of a dependent of dropped work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// Take the dropped item out of the dependent's `depends_on`.
    Remove,
    /// Drop the dependent too, which asks the same of its own dependents.
    Drop,
    /// Keep the dependency, which stays unmet.
    Keep,
}

impl FromStr for Answer {
    type Err = String;

    fn from_str(text: &str) -> Result<Answer, String> {
        match text {
            "remove" => Ok(Answer::Remove),
            "drop" => Ok(Answer::Drop),
            "keep" => Ok(Answer::Keep),
            other => Err(format!("`{other}` is not remove, drop or keep")),
        }
    }
}

/// The answers given to the question of a drop: one for every dependent,
/// one per dependent by `<node>#<id>`, or both, the one per dependent winning.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Answers {
    /// The answer for every dependent not named in `each`.
    pub all: Option<Answer>,
    /// The answer for one dependent, by `<node>#<id>`.
    pub each: BTreeMap<String, Answer>,
}

impl Answers {
    /// The answer for the dependent `reference`, if one was given.
    fn of(&self, reference: &str) -> Option<Answer> {
        self.each.get(reference).copied().or(self.all)
    }
}

/// Whom a status entering the `waiting` category waits for, and why.
#[derive(Debug, Clone, Default)]
pub struct Wait {
    /// Handles declared under the node's `[people]`.
    pub people: Vec<String>,
    /// `review`, `validation`, `answer` or `other`.
    pub on: Option<String>,
}

/// One item to move and the status it moves to.
pub struct Move<'a> {
    /// The item.
    pub item: &'a Item,
    /// The status id it takes.
    pub status: String,
    /// Whom it waits for, when the status is in the `waiting` category.
    pub wait: Option<Wait>,
}

/// A dependent of dropped work still waiting for an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dependent {
    /// `<node>#<id>` of the item whose `depends_on` names the dropped work.
    pub reference: String,
    /// Its title.
    pub title: Option<String>,
    /// Its status.
    pub status: Option<String>,
    /// `<node>#<id>` of the dropped work it names.
    pub depends_on: String,
    /// The tasks and stories that inherit this dependency from it, a story
    /// or an epic, by `<node>#<id>`.
    pub inherited_by: Vec<String>,
}

/// Why a plan writes nothing.
#[derive(Debug, PartialEq)]
pub enum Refusal {
    /// A status, a person or an item that cannot be written.
    Invalid(String),
    /// Dependents of dropped work without an answer.
    Unanswered(Vec<Dependent>),
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Invalid(message) => formatter.write_str(message),
            Refusal::Unanswered(dependents) => {
                write!(
                    formatter,
                    "dropping leaves {} without an answer: say `--dependents remove|drop|keep` for all, or `--dependent <ref>=remove|drop|keep` for each:",
                    if dependents.len() == 1 {
                        "one dependent".to_owned()
                    } else {
                        format!("{} dependents", dependents.len())
                    }
                )?;
                for dependent in dependents {
                    write!(
                        formatter,
                        "\n  {}  {}  ({}) depends on {}",
                        dependent.reference,
                        dependent.title.as_deref().unwrap_or(""),
                        dependent.status.as_deref().unwrap_or("no status"),
                        dependent.depends_on
                    )?;
                    if !dependent.inherited_by.is_empty() {
                        write!(
                            formatter,
                            ", inherited by {}",
                            dependent.inherited_by.join(", ")
                        )?;
                    }
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for Refusal {}

/// One status written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Moved {
    /// `<node>#<id>` of the item.
    pub reference: String,
    /// Its status before.
    pub from: Option<String>,
    /// Its status after.
    pub to: String,
    /// The dropped work whose drop moved it, when it was dropped as a
    /// dependent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dropped_with: Option<String>,
}

/// One dependency of a dependent settled by the question of a drop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Settled {
    /// `<node>#<id>` of the dependent.
    pub reference: String,
    /// `<node>#<id>` of the dropped work it named.
    pub dependency: String,
}

/// Everything a status change writes, computed before writing anything.
#[derive(Debug, Default, Serialize)]
pub struct Plan {
    /// The statuses written, the requested ones first.
    pub moved: Vec<Moved>,
    /// The dependencies taken out of a `depends_on`.
    pub removed: Vec<Settled>,
    /// The dependencies kept, unmet.
    pub kept: Vec<Settled>,
    /// The files to write and their new text.
    #[serde(skip)]
    files: BTreeMap<PathBuf, String>,
}

impl Plan {
    /// Writes every file of the plan.
    ///
    /// # Errors
    ///
    /// Fails when a file cannot be written.
    pub fn write(&self) -> Result<()> {
        for (file, text) in &self.files {
            std::fs::write(file, text).with_context(|| format!("writing {}", file.display()))?;
        }
        Ok(())
    }

    /// Writes every file of the plan but `kept`, which the caller writes
    /// itself with more than a status, and returns the files written.
    ///
    /// # Errors
    ///
    /// Fails when a file cannot be written.
    pub fn write_except(&self, kept: &Path) -> Result<Vec<PathBuf>> {
        let mut written = Vec::new();
        for (file, text) in self.files.iter().filter(|(file, _)| file.as_path() != kept) {
            std::fs::write(file, text).with_context(|| format!("writing {}", file.display()))?;
            written.push(file.clone());
        }
        Ok(written)
    }
}

/// A move to plan, with the dropped work whose drop asked for it.
type Follow<'a> = (Move<'a>, Option<String>);

/// A header being rewritten, read once from disk.
struct Draft {
    header: Mapping,
    body: String,
}

/// The state of a plan being built.
struct Planner<'a> {
    tree: &'a Tree,
    today: String,
    at: String,
    index: Index<'a>,
    resolver: Resolver<'a>,
    drafts: BTreeMap<PathBuf, Draft>,
    dropping: HashSet<PathBuf>,
    asked: HashSet<(PathBuf, PathBuf)>,
    unanswered: Vec<Dependent>,
    plan: Plan,
}

/// Plans `moves` with the `answers` given to the question of a drop, and
/// returns everything it would write; nothing is written.
///
/// # Errors
///
/// Returns a [`Refusal`] when a status is not in the item's workflow, a
/// waiting item names nobody or someone not declared, a dependent of dropped
/// work has no answer, or a dependent to drop has no status of the `dropped`
/// category in its workflow. Fails when a file cannot be read.
pub fn plan<'a>(
    tree: &'a Tree,
    moves: Vec<Move<'a>>,
    answers: &Answers,
    today: &str,
) -> Result<Result<Plan, Refusal>> {
    let mut planner = Planner {
        tree,
        today: today.to_owned(),
        at: super::history::now(),
        index: Index::new(tree),
        resolver: Resolver::new(tree),
        drafts: BTreeMap::new(),
        dropping: HashSet::new(),
        asked: HashSet::new(),
        unanswered: Vec::new(),
        plan: Plan::default(),
    };
    let mut queue: Vec<Follow<'a>> = moves.into_iter().map(|change| (change, None)).collect();
    queue.reverse();
    while let Some((change, dropped_with)) = queue.pop() {
        let dropped = match planner.apply(&change, dropped_with)? {
            Ok(dropped) => dropped,
            Err(refusal) => return Ok(Err(refusal)),
        };
        if !dropped {
            continue;
        }
        let follow = match planner.ask(change.item, answers)? {
            Ok(follow) => follow,
            Err(refusal) => return Ok(Err(refusal)),
        };
        for dependent in follow.into_iter().rev() {
            queue.push(dependent);
        }
    }
    if !planner.unanswered.is_empty() {
        return Ok(Err(Refusal::Unanswered(planner.unanswered)));
    }
    let mut plan = planner.plan;
    for (file, draft) in planner.drafts {
        plan.files
            .insert(file, item::render(&draft.header, &draft.body)?);
    }
    Ok(Ok(plan))
}

impl<'a> Planner<'a> {
    /// The header of `item` as this plan has it so far.
    fn draft(&mut self, item: &Item) -> Result<Result<&mut Draft, Refusal>> {
        if !self.drafts.contains_key(&item.file) {
            let text = std::fs::read_to_string(&item.file)
                .with_context(|| format!("reading {}", item.file.display()))?;
            let document = Document::parse(&text);
            let Header::Present(header) = document.header else {
                return Ok(Err(Refusal::Invalid(format!(
                    "{} has no versioned header; run `ariane migrate` first",
                    item.relative.display()
                ))));
            };
            self.drafts.insert(
                item.file.clone(),
                Draft {
                    header,
                    body: document.body,
                },
            );
        }
        Ok(Ok(self
            .drafts
            .get_mut(&item.file)
            .expect("the draft was just inserted")))
    }

    /// Writes the status of `change` into its draft with what follows it,
    /// and tells whether the item enters the `dropped` category, a task, a
    /// story or an epic.
    fn apply(
        &mut self,
        change: &Move<'_>,
        dropped_with: Option<String>,
    ) -> Result<Result<bool, Refusal>> {
        let tree = self.tree;
        let item = change.item;
        let reference = name(item);
        if let Err(message) = super::check(tree, item, Some(&change.status)) {
            return Ok(Err(Refusal::Invalid(format!("{reference}: {message}"))));
        }
        let people = tree.configs.effective(&item.node).people;
        if let Some(wait) = &change.wait
            && let Some(unknown) = wait
                .people
                .iter()
                .find(|handle| !people.contains_key(*handle))
        {
            return Ok(Err(Refusal::Invalid(format!(
                "`{unknown}` is not declared under `[people]` of `{}`",
                item.node
            ))));
        }
        let today = self.today.clone();
        let at = self.at.clone();
        let draft = match self.draft(item)? {
            Ok(draft) => draft,
            Err(refusal) => return Ok(Err(refusal)),
        };
        let header = &mut draft.header;
        let before = super::category(tree, item, header);
        let mark = Mark::of(header, item.kind);
        let from = header
            .get("status")
            .and_then(Value::as_str)
            .map(str::to_owned);
        item::set_key(header, "status", Some(Value::String(change.status.clone())));
        let after = super::category(tree, item, header);
        if after == Some(Category::Waiting)
            && let Some(wait) = &change.wait
        {
            let people = wait.people.iter().cloned().map(Value::String).collect();
            item::set_key(header, "waiting_for", Some(Value::Sequence(people)));
            if let Some(on) = &wait.on {
                item::set_key(header, "waiting_on", Some(Value::String(on.clone())));
            }
            if before != Some(Category::Waiting) || header.get("waiting_since").is_none() {
                item::set_key(header, "waiting_since", Some(Value::String(today.clone())));
            }
        }
        if let Err(message) = super::settle_waiting(tree, item, header) {
            return Ok(Err(Refusal::Invalid(format!("{reference}: {message}"))));
        }
        super::settle(tree, item, header, before, &today);
        history::record(header, item.kind, &mark, &at);
        self.plan.moved.push(Moved {
            reference,
            from,
            to: change.status.clone(),
            dropped_with,
        });
        let dropped =
            after == Some(Category::Dropped) && before != Some(Category::Dropped) && is_work(item);
        if dropped {
            self.dropping.insert(item.file.clone());
        }
        Ok(Ok(dropped))
    }

    /// Asks what becomes of each dependent of the dropped `item`: settles
    /// those answered `remove` or `keep`, records those without an answer,
    /// and returns the moves of those answered `drop`.
    fn ask(
        &mut self,
        dropped: &'a Item,
        answers: &Answers,
    ) -> Result<Result<Vec<Follow<'a>>, Refusal>> {
        let tree = self.tree;
        let dependency = name(dropped);
        let mut follow = Vec::new();
        let holders: Vec<&'a Item> = tree
            .items
            .iter()
            .filter(|candidate| {
                !candidate.archived
                    && is_work(candidate)
                    && !std::ptr::eq(*candidate, dropped)
                    && candidate
                        .document
                        .texts("depends_on")
                        .into_iter()
                        .any(|raw| self.names(raw, candidate, dropped))
            })
            .collect();
        for holder in holders {
            if self.dropping.contains(&holder.file)
                || !self
                    .asked
                    .insert((holder.file.clone(), dropped.file.clone()))
                || self.closed(holder)
            {
                continue;
            }
            let reference = name(holder);
            match answers.of(&reference) {
                None => {
                    let inherited_by = self.inheritors(holder);
                    self.unanswered.push(Dependent {
                        reference,
                        title: holder.document.text("title").map(str::to_owned),
                        status: holder.document.text("status").map(str::to_owned),
                        depends_on: dependency.clone(),
                        inherited_by,
                    });
                }
                Some(Answer::Keep) => self.plan.kept.push(Settled {
                    reference,
                    dependency: dependency.clone(),
                }),
                Some(Answer::Remove) => {
                    let naming: Vec<String> = holder
                        .document
                        .texts("depends_on")
                        .into_iter()
                        .filter(|raw| self.names(raw, holder, dropped))
                        .map(str::to_owned)
                        .collect();
                    let draft = match self.draft(holder)? {
                        Ok(draft) => draft,
                        Err(refusal) => return Ok(Err(refusal)),
                    };
                    remove_dependency(&mut draft.header, |raw| {
                        naming.iter().any(|named| named == raw)
                    });
                    self.plan.removed.push(Settled {
                        reference,
                        dependency: dependency.clone(),
                    });
                }
                Some(Answer::Drop) => {
                    let Some(status) = first_dropped(tree, &holder.node) else {
                        return Ok(Err(Refusal::Invalid(format!(
                            "{reference} cannot be dropped: the workflow of `{}` has no status of the `dropped` category",
                            holder.node
                        ))));
                    };
                    self.dropping.insert(holder.file.clone());
                    follow.push((
                        Move {
                            item: holder,
                            status,
                            wait: None,
                        },
                        Some(dependency.clone()),
                    ));
                }
            }
        }
        Ok(Ok(follow))
    }

    /// Tells whether `raw`, written in `holder`'s `depends_on`, names `target`.
    fn names(&self, raw: &str, holder: &Item, target: &Item) -> bool {
        self.index
            .resolve(raw, &holder.node)
            .is_some_and(|found| std::ptr::eq(found, target))
    }

    /// Tells whether `item` is finished, `done` or `dropped`, as this plan
    /// leaves it.
    fn closed(&self, item: &Item) -> bool {
        let category = match self.drafts.get(&item.file) {
            Some(draft) => super::category(self.tree, item, &draft.header),
            None => item
                .document
                .text("status")
                .and_then(|status| self.tree.configs.category(&item.node, status)),
        };
        category.is_some_and(Category::is_closed)
    }

    /// The open tasks and stories under the story or the epic `holder`,
    /// which inherit its `depends_on`.
    fn inheritors(&self, holder: &Item) -> Vec<String> {
        if !matches!(holder.kind, Kind::Story | Kind::Epic) {
            return Vec::new();
        }
        self.tree
            .items
            .iter()
            .filter(|candidate| {
                !candidate.archived
                    && matches!(candidate.kind, Kind::Task | Kind::Story)
                    && !std::ptr::eq(*candidate, holder)
                    && !self.closed(candidate)
            })
            .filter(|candidate| {
                let (story, epic) = self.resolver.containers(candidate);
                [story, epic]
                    .into_iter()
                    .flatten()
                    .any(|container| std::ptr::eq(container, holder))
            })
            .map(name)
            .collect()
    }
}

/// Tells whether `item` is work whose drop asks about its dependents: a task,
/// a story or an epic.
pub fn is_work(item: &Item) -> bool {
    matches!(item.kind, Kind::Task | Kind::Story | Kind::Epic)
}

/// `<node>#<id>` of `item`, or its path when it has no id.
fn name(item: &Item) -> String {
    item.reference()
        .unwrap_or_else(|| item.relative.display().to_string())
}

/// The first status of the `dropped` category in the workflow of `node`.
fn first_dropped(tree: &Tree, node: &NodePath) -> Option<String> {
    tree.configs
        .effective(node)
        .workflow
        .into_iter()
        .find(|status| status.category == Category::Dropped)
        .map(|status| status.id)
}

/// Takes out of the `depends_on` of `header` every entry `matches`
/// accepts, and the key when nothing is left.
fn remove_dependency(header: &mut Mapping, matches: impl Fn(&str) -> bool) {
    let kept: Vec<Value> = match header.get("depends_on") {
        Some(Value::Sequence(list)) => list
            .iter()
            .filter(|entry| !entry.as_str().is_some_and(&matches))
            .cloned()
            .collect(),
        Some(Value::String(single)) if matches(single) => Vec::new(),
        _ => return,
    };
    item::set_key(
        header,
        "depends_on",
        (!kept.is_empty()).then_some(Value::Sequence(kept)),
    );
}

/// Unit tests of status changes and of the question a drop asks.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;

    const WORKFLOW: &str = "[people.apollo]\nname = \"Apollo\"\n\n[[workflow]]\nid = \"todo\"\nlabel = \"To do\"\ncategory = \"todo\"\n\n[[workflow]]\nid = \"doing\"\nlabel = \"Doing\"\ncategory = \"in_progress\"\n\n[[workflow]]\nid = \"review\"\nlabel = \"Review\"\ncategory = \"waiting\"\n\n[[workflow]]\nid = \"blocked\"\nlabel = \"Blocked\"\ncategory = \"blocked\"\n\n[[workflow]]\nid = \"done\"\nlabel = \"Done\"\ncategory = \"done\"\n\n[[workflow]]\nid = \"dropped\"\nlabel = \"Dropped\"\ncategory = \"dropped\"\n";

    fn item(kind: &str, id: &str, status: &str, extra: &str) -> (String, String) {
        (
            format!("hermes/{kind}/{id}-x.md"),
            format!(
                "---\nariane: 3\nnode: hermes\nid: {id}\ntitle: Item {id}\nstatus: {status}\n{extra}---\n\nBody.\n"
            ),
        )
    }

    fn repo(items: &[(String, String)]) -> Repo {
        let repo = Repo::new();
        repo.write("hermes/node.toml", WORKFLOW);
        for (path, text) in items {
            repo.write(path, text);
        }
        repo
    }

    fn run(
        repo: &Repo,
        reference: &str,
        status: &str,
        wait: Option<Wait>,
        answers: &Answers,
    ) -> Result<Plan, Refusal> {
        let tree = Tree::load(repo.root()).unwrap();
        let item = crate::show::find(&tree, reference, None).unwrap();
        let moves = vec![Move {
            item,
            status: status.to_owned(),
            wait,
        }];
        let planned = plan(&tree, moves, answers, "2030-05-01").unwrap();
        if let Ok(plan) = &planned {
            plan.write().unwrap();
        }
        planned
    }

    fn read(repo: &Repo, relative: &str) -> String {
        std::fs::read_to_string(repo.root().join("tree").join(relative)).unwrap()
    }

    fn all(answer: Answer) -> Answers {
        Answers {
            all: Some(answer),
            ..Answers::default()
        }
    }

    #[test]
    fn entering_done_writes_the_closing_date_and_leaving_it_removes_it() {
        let repo = repo(&[item("tasks", "T1", "doing", "")]);
        run(&repo, "hermes#T1", "done", None, &Answers::default()).unwrap();
        assert!(read(&repo, "hermes/tasks/T1-x.md").contains("status: done\nclosed: 2030-05-01\n"));
        run(&repo, "hermes#T1", "todo", None, &Answers::default()).unwrap();
        assert!(!read(&repo, "hermes/tasks/T1-x.md").contains("closed:"));
    }

    #[test]
    fn a_claim_lasts_in_progress_waiting_and_blocked_and_ends_elsewhere() {
        let repo = repo(&[item("tasks", "T1", "doing", "claimed_by: apollo\n")]);
        run(&repo, "hermes#T1", "blocked", None, &Answers::default()).unwrap();
        assert!(read(&repo, "hermes/tasks/T1-x.md").contains("claimed_by: apollo"));
        run(&repo, "hermes#T1", "todo", None, &Answers::default()).unwrap();
        assert!(!read(&repo, "hermes/tasks/T1-x.md").contains("claimed_by"));
    }

    #[test]
    fn waiting_names_whom_and_since_when_and_leaving_it_clears_the_keys() {
        let repo = repo(&[item("tasks", "T1", "doing", "")]);
        let nobody = run(&repo, "hermes#T1", "review", None, &Answers::default());
        assert!(
            matches!(nobody, Err(Refusal::Invalid(message)) if message.contains("waiting_for"))
        );
        let stranger = Wait {
            people: vec!["nobody".to_owned()],
            on: None,
        };
        let unknown = run(
            &repo,
            "hermes#T1",
            "review",
            Some(stranger),
            &Answers::default(),
        );
        assert!(matches!(unknown, Err(Refusal::Invalid(message)) if message.contains("nobody")));
        let apollo = Wait {
            people: vec!["apollo".to_owned()],
            on: Some("review".to_owned()),
        };
        run(
            &repo,
            "hermes#T1",
            "review",
            Some(apollo),
            &Answers::default(),
        )
        .unwrap();
        let text = read(&repo, "hermes/tasks/T1-x.md");
        assert!(
            text.contains(
                "waiting_for:\n- apollo\nwaiting_on: review\nwaiting_since: 2030-05-01\n"
            )
        );
        run(&repo, "hermes#T1", "doing", None, &Answers::default()).unwrap();
        assert!(!read(&repo, "hermes/tasks/T1-x.md").contains("waiting_"));
    }

    #[test]
    fn a_status_outside_the_workflow_is_refused_and_nothing_is_written() {
        let repo = repo(&[item("tasks", "T1", "doing", "")]);
        let refused = run(&repo, "hermes#T1", "shipped", None, &Answers::default());
        assert!(
            matches!(refused, Err(Refusal::Invalid(message)) if message.contains("not in the workflow"))
        );
        assert!(read(&repo, "hermes/tasks/T1-x.md").contains("status: doing"));
    }

    #[test]
    fn a_drop_without_answers_lists_its_dependents_with_the_tasks_inheriting_and_writes_nothing() {
        let repo = repo(&[
            item("tasks", "T1", "doing", ""),
            item("tasks", "T2", "todo", "depends_on:\n- T1\n"),
            item("tasks", "T3", "todo", "parent: S1\n"),
            item(
                "tasks",
                "T4",
                "done",
                "depends_on:\n- T1\nclosed: 2030-01-01\n",
            ),
            item("stories", "S1", "todo", "depends_on:\n- hermes#T1\n"),
        ]);
        let refused = run(&repo, "hermes#T1", "dropped", None, &Answers::default());
        let Err(Refusal::Unanswered(dependents)) = refused else {
            panic!("expected the dependents, got {refused:?}");
        };
        let references: Vec<&str> = dependents
            .iter()
            .map(|dependent| dependent.reference.as_str())
            .collect();
        assert_eq!(references, ["hermes#S1", "hermes#T2"]);
        assert_eq!(dependents[0].inherited_by, ["hermes#T3"]);
        assert!(dependents[1].inherited_by.is_empty());
        assert!(read(&repo, "hermes/tasks/T1-x.md").contains("status: doing"));
    }

    #[test]
    fn remove_takes_the_dropped_item_out_of_each_depends_on() {
        let repo = repo(&[
            item("tasks", "T1", "doing", ""),
            item("tasks", "T2", "todo", "depends_on:\n- T1\n- T5\n"),
            item("tasks", "T5", "todo", ""),
            item("stories", "S1", "todo", "depends_on:\n- hermes#T1\n"),
        ]);
        let plan = run(&repo, "hermes#T1", "dropped", None, &all(Answer::Remove)).unwrap();
        assert_eq!(plan.removed.len(), 2);
        assert!(read(&repo, "hermes/tasks/T2-x.md").contains("depends_on:\n- T5\n"));
        assert!(!read(&repo, "hermes/stories/S1-x.md").contains("depends_on"));
    }

    #[test]
    fn keep_leaves_the_dependency_and_says_so() {
        let repo = repo(&[
            item("tasks", "T1", "doing", ""),
            item("tasks", "T2", "todo", "depends_on:\n- T1\n"),
        ]);
        let plan = run(&repo, "hermes#T1", "dropped", None, &all(Answer::Keep)).unwrap();
        assert_eq!(plan.kept[0].reference, "hermes#T2");
        assert!(read(&repo, "hermes/tasks/T2-x.md").contains("depends_on:\n- T1\n"));
    }

    #[test]
    fn drop_drops_the_dependent_and_asks_again_about_its_own_dependents() {
        let repo = repo(&[
            item("tasks", "T1", "doing", ""),
            item(
                "tasks",
                "T2",
                "doing",
                "depends_on:\n- T1\nclaimed_by: apollo\n",
            ),
            item("tasks", "T3", "todo", "depends_on:\n- T2\n"),
        ]);
        let one = Answers {
            all: None,
            each: BTreeMap::from([("hermes#T2".to_owned(), Answer::Drop)]),
        };
        let refused = run(&repo, "hermes#T1", "dropped", None, &one);
        let Err(Refusal::Unanswered(dependents)) = refused else {
            panic!("expected the nested dependent, got {refused:?}");
        };
        assert_eq!(dependents[0].reference, "hermes#T3");
        assert_eq!(dependents[0].depends_on, "hermes#T2");
        assert!(read(&repo, "hermes/tasks/T2-x.md").contains("status: doing"));
        let both = Answers {
            all: Some(Answer::Remove),
            each: one.each.clone(),
        };
        let plan = run(&repo, "hermes#T1", "dropped", None, &both).unwrap();
        assert_eq!(plan.moved[1].dropped_with.as_deref(), Some("hermes#T1"));
        let second = read(&repo, "hermes/tasks/T2-x.md");
        assert!(second.contains("status: dropped"));
        assert!(!second.contains("claimed_by"));
        assert!(!read(&repo, "hermes/tasks/T3-x.md").contains("depends_on"));
    }

    #[test]
    fn a_dependent_dropped_by_the_same_plan_or_already_closed_is_not_asked() {
        let repo = repo(&[
            item("stories", "S1", "todo", ""),
            item("tasks", "T1", "todo", "parent: S1\n"),
            item("tasks", "T2", "todo", "depends_on:\n- S1\n- T3\n"),
            item("tasks", "T3", "todo", "depends_on:\n- S1\n"),
            item("tasks", "T4", "dropped", "depends_on:\n- S1\n"),
        ]);
        let plan = run(&repo, "hermes#S1", "dropped", None, &all(Answer::Drop)).unwrap();
        let moved: Vec<&str> = plan
            .moved
            .iter()
            .map(|moved| moved.reference.as_str())
            .collect();
        assert_eq!(moved, ["hermes#S1", "hermes#T2", "hermes#T3"]);
    }
}
