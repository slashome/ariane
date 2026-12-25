//! Whether a piece of work can start: the rule *Ready* of SPEC.md §1.3
//! (ADR-0042 §3), computed in this one place for the forecast, the CLI and
//! the interface.
//!
//! A task, a story or an epic is ready when every item named in its own
//! `depends_on`, its story's and its epic's is met, and every release its
//! effective release waits for is delivered. A task, or a story or an epic
//! not split yet, is met in the `done` category; a split story or epic when
//! it is not dropped and all its work that is not dropped is done; a question
//! when `answered` or `dropped`. A dependency on dropped work, on an item
//! that does not exist, or on work caught in a cycle is never met.
//!
//! [`Resolver::dependencies`] classifies each dependency, which the forecast
//! turns into scheduling constraints; [`Resolver::readiness`] sums them up,
//! releases included, for the rows of `ariane tasks`, `ariane show` and the
//! interface.

use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::item::Kind;
use crate::node::{Category, Effective};
use crate::relations::Index;
use crate::release;
use crate::release::depends::{self, Key, Target};
use crate::tree::{Item, NodePath, Tree, full_reference, parse_reference};

/// Why a dependency is not met.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// Work not in the `done` category yet, or a split story or epic with
    /// work left.
    NotDone,
    /// A task, a story or an epic of the `dropped` category (ADR-0042 §4 bis).
    Dropped,
    /// A question neither `answered` nor `dropped` (ADR-0031).
    OpenQuestion,
    /// A reference to no item.
    Missing,
    /// Work caught in a dependency cycle: it can never be done first.
    Cycle,
    /// A release the item's release waits for, neither closed nor with all
    /// its work finished (ADR-0030).
    ReleaseNotDelivered,
}

/// Whether one dependency is met.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Met: it holds nothing back.
    Met,
    /// Not met, and why.
    Unmet(Reason),
}

/// One item named in the `depends_on` of a piece of work, its story or its
/// epic.
#[derive(Debug, Clone)]
pub struct Dependency {
    /// `<node>#<id>`, or the reference as written when it does not parse.
    pub reference: String,
    /// Whether it is met.
    pub status: Status,
    /// `<node>#<id>` of the story or the epic whose `depends_on` names it;
    /// `None` when the item names it itself.
    pub inherited_from: Option<String>,
}

/// One dependency or release that holds a piece of work back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unmet {
    /// `<node>#<id>` of the item, or `<node>@<release>` of the release.
    pub reference: String,
    /// Why it is not met.
    pub reason: Reason,
}

/// Whether a piece of work is ready, and what holds it back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Readiness {
    /// Every dependency met and every release waited for delivered.
    pub ready: bool,
    /// What is not met, own dependencies first, then the story's, the
    /// epic's, then the releases.
    pub unmet: Vec<Unmet>,
}

/// The rule *Ready* over one loaded tree: built once, asked for any item.
pub struct Resolver<'a> {
    /// The tree the items come from.
    tree: &'a Tree,
    /// Every item with an id.
    index: Index<'a>,
    /// The tasks and stories under each story and epic, by its reference.
    children: HashMap<String, Vec<&'a Item>>,
    /// The groups of work caught in a dependency cycle, found on first need.
    cycles: OnceCell<Vec<Vec<&'a Item>>>,
    /// The work caught in a dependency cycle, found on first need.
    cyclic: OnceCell<HashSet<*const Item>>,
    /// The pieces of work of each declared release, found on first need.
    work_by_release: OnceCell<HashMap<Key, Vec<&'a Item>>>,
    /// The effective configuration of each node read so far.
    configs: RefCell<HashMap<NodePath, Effective>>,
}

impl<'a> Resolver<'a> {
    /// Prepares the rule for `tree`.
    pub fn new(tree: &'a Tree) -> Resolver<'a> {
        let index = Index::new(tree);
        let mut children: HashMap<String, Vec<&'a Item>> = HashMap::new();
        for item in &tree.items {
            if !matches!(item.kind, Kind::Task | Kind::Story) {
                continue;
            }
            let Some(parent) = item
                .document
                .text("parent")
                .and_then(|raw| index.resolve(raw, &item.node))
            else {
                continue;
            };
            let fits = matches!(
                (parent.kind, item.kind),
                (Kind::Story, Kind::Task) | (Kind::Epic, Kind::Story)
            );
            if let (true, Some(reference)) = (fits, parent.reference()) {
                children.entry(reference).or_default().push(item);
            }
        }
        Resolver {
            tree,
            index,
            children,
            cycles: OnceCell::new(),
            cyclic: OnceCell::new(),
            work_by_release: OnceCell::new(),
            configs: RefCell::new(HashMap::new()),
        }
    }

    /// The story and the epic `item` belongs to: for a task, its story and
    /// that story's epic; for a story, itself and its epic; for an epic,
    /// itself.
    pub fn containers(&self, item: &'a Item) -> (Option<&'a Item>, Option<&'a Item>) {
        let parent = |child: &Item, kind: Kind| {
            child
                .document
                .text("parent")
                .and_then(|raw| self.index.resolve(raw, &child.node))
                .filter(|parent| parent.kind == kind)
        };
        match item.kind {
            Kind::Task => {
                let story = parent(item, Kind::Story);
                (story, story.and_then(|story| parent(story, Kind::Epic)))
            }
            Kind::Story => (Some(item), parent(item, Kind::Epic)),
            Kind::Epic => (None, Some(item)),
            _ => (None, None),
        }
    }

    /// Every item named in the `depends_on` of `item`, its story's and its
    /// epic's, once each, in that order, with whether it is met. A dependency
    /// on the item itself or on its own story or epic is left out: that work
    /// contains it.
    pub fn dependencies(&self, item: &'a Item) -> Vec<Dependency> {
        self.named(item)
            .into_iter()
            .map(|(reference, target, holder)| Dependency {
                status: target.map_or(Status::Unmet(Reason::Missing), |target| {
                    self.status_of(target)
                }),
                reference,
                inherited_from: (!std::ptr::eq(holder, item))
                    .then(|| holder.reference())
                    .flatten(),
            })
            .collect()
    }

    /// The references [`Resolver::dependencies`] lists, with the item each
    /// names and the item whose `depends_on` names it, before telling whether
    /// they are met.
    fn named(&self, item: &'a Item) -> Vec<(String, Option<&'a Item>, &'a Item)> {
        let (story, epic) = self.containers(item);
        let own: Vec<&'a Item> = [Some(item), story, epic].into_iter().flatten().collect();
        let mut found: Vec<(String, Option<&'a Item>, &'a Item)> = Vec::new();
        for &holder in &own {
            for raw in holder.document.texts("depends_on") {
                let target = self.index.resolve(raw, &holder.node);
                if target.is_some_and(|target| own.iter().any(|mine| std::ptr::eq(*mine, target))) {
                    continue;
                }
                let reference = target.and_then(Item::reference).unwrap_or_else(|| {
                    parse_reference(raw, &holder.node)
                        .map_or_else(|| raw.to_owned(), |(node, id)| full_reference(&node, &id))
                });
                if !found.iter().any(|(known, _, _)| *known == reference) {
                    found.push((reference, target, holder));
                }
            }
        }
        found
    }

    /// Whether `item` is ready, and what holds it back; `None` for an item
    /// that is not work: neither a task, a story nor an epic.
    pub fn readiness(&self, item: &'a Item) -> Option<Readiness> {
        if !self.is_work(item) {
            return None;
        }
        let mut unmet: Vec<Unmet> = self
            .dependencies(item)
            .into_iter()
            .filter_map(|dependency| match dependency.status {
                Status::Met => None,
                Status::Unmet(reason) => Some(Unmet {
                    reference: dependency.reference,
                    reason,
                }),
            })
            .collect();
        unmet.extend(
            self.undelivered_releases(item)
                .into_iter()
                .map(|key| Unmet {
                    reference: key.to_string(),
                    reason: Reason::ReleaseNotDelivered,
                }),
        );
        Some(Readiness {
            ready: unmet.is_empty(),
            unmet,
        })
    }

    /// Whether a dependency on `target`, an existing item, is met.
    fn status_of(&self, target: &'a Item) -> Status {
        if target.kind == Kind::Question {
            return match target.document.text("status") {
                Some("answered" | "dropped") => Status::Met,
                _ => Status::Unmet(Reason::OpenQuestion),
            };
        }
        if self.is_work(target) && self.category(target) == Some(Category::Dropped) {
            return Status::Unmet(Reason::Dropped);
        }
        if !self.waits_on(target) {
            Status::Met
        } else if self.cyclic().contains(&std::ptr::from_ref(target)) {
            Status::Unmet(Reason::Cycle)
        } else {
            Status::Unmet(Reason::NotDone)
        }
    }

    /// Tells whether `item` is a task, a story or an epic.
    fn is_work(&self, item: &Item) -> bool {
        matches!(item.kind, Kind::Task | Kind::Story | Kind::Epic)
    }

    /// The category of `item`'s status in its node's workflow, if known.
    fn category(&self, item: &Item) -> Option<Category> {
        self.tree
            .configs
            .category(&item.node, item.document.text("status")?)
    }

    /// Tells whether `item` is a story with tasks or an epic with stories.
    fn is_split(&self, item: &Item) -> bool {
        matches!(item.kind, Kind::Story | Kind::Epic)
            && item
                .reference()
                .and_then(|reference| self.children.get(&reference))
                .is_some_and(|children| !children.is_empty())
    }

    /// The pieces of work of `item` that are not dropped: itself when it is a
    /// task or not split, else the work of its children that are not dropped.
    fn work_of(&self, item: &'a Item) -> Vec<&'a Item> {
        if self.category(item) == Some(Category::Dropped) {
            return Vec::new();
        }
        if !self.is_split(item) {
            return vec![item];
        }
        item.reference()
            .and_then(|reference| self.children.get(&reference))
            .into_iter()
            .flatten()
            .flat_map(|child| self.work_of(child))
            .collect()
    }

    /// Tells whether a piece of work is in the `done` category.
    fn is_done(&self, item: &Item) -> bool {
        self.category(item) == Some(Category::Done)
    }

    /// Tells whether a dependency on `target`, neither a question nor
    /// dropped work, waits: work not done yet, a split story or epic with
    /// work left, or another kind of item whose status is not closed.
    fn waits_on(&self, target: &'a Item) -> bool {
        if !self.is_work(target) {
            return !self.category(target).is_some_and(Category::is_closed);
        }
        if self.category(target) == Some(Category::Dropped) {
            return false;
        }
        if self.is_split(target) {
            !self.work_of(target).iter().all(|work| self.is_done(work))
        } else {
            !self.is_done(target)
        }
    }

    /// The groups of work that wait on each other in a loop, each in tree
    /// order, the groups in the order of their first item: a piece of work
    /// waits on each dependency its status does not meet, its story's and
    /// its epic's included, and a split story or epic on each of its children
    /// not finished. Work already finished breaks a loop, so it is never in
    /// one.
    pub fn cycles(&self) -> &[Vec<&'a Item>] {
        self.cycles.get_or_init(|| {
            let work: Vec<&'a Item> = self
                .tree
                .items
                .iter()
                .filter(|item| self.is_work(item))
                .collect();
            let position: HashMap<*const Item, usize> = work
                .iter()
                .enumerate()
                .map(|(index, item)| (std::ptr::from_ref(*item), index))
                .collect();
            let edges: Vec<Vec<usize>> = work
                .iter()
                .map(|item| {
                    let mut next: Vec<usize> = Vec::new();
                    if self.waits_on(item) {
                        for (_, target, _) in self.named(item) {
                            if let Some(target) = target
                                && self.is_work(target)
                                && self.waits_on(target)
                                && let Some(at) = position.get(&std::ptr::from_ref(target))
                            {
                                next.push(*at);
                            }
                        }
                    }
                    if self.is_split(item) {
                        let children = item
                            .reference()
                            .and_then(|reference| self.children.get(&reference));
                        for child in children.into_iter().flatten() {
                            if self.waits_on(child)
                                && let Some(at) = position.get(&std::ptr::from_ref(*child))
                            {
                                next.push(*at);
                            }
                        }
                    }
                    next
                })
                .collect();
            cyclic_components(&edges)
                .into_iter()
                .map(|members| members.into_iter().map(|index| work[index]).collect())
                .collect()
        })
    }

    /// The work caught in a cycle of waits, as [`Resolver::cycles`] finds it.
    fn cyclic(&self) -> &HashSet<*const Item> {
        self.cyclic.get_or_init(|| {
            self.cycles()
                .iter()
                .flatten()
                .map(|item| std::ptr::from_ref(*item))
                .collect()
        })
    }

    /// The releases the effective release of `item` waits for, directly or
    /// through the releases they wait for, up to a closed one, that are not
    /// delivered: neither closed nor with all their work finished.
    fn undelivered_releases(&self, item: &'a Item) -> Vec<Key> {
        let Some(start) = self.release_key(item) else {
            return Vec::new();
        };
        let mut seen: Vec<Key> = vec![start.clone()];
        let mut queue: Vec<Key> = vec![start];
        let mut undelivered = Vec::new();
        while let Some(key) = queue.pop() {
            for (next, closed) in self.waits_for(&key) {
                if seen.contains(&next) {
                    continue;
                }
                seen.push(next.clone());
                if closed {
                    continue;
                }
                if !self.is_delivered(&next) {
                    undelivered.push(next.clone());
                }
                queue.push(next);
            }
        }
        undelivered.sort();
        undelivered
    }

    /// The releases `key` names in `depends_on`, each with whether it is
    /// closed; parking releases and references to nothing left out.
    fn waits_for(&self, key: &Key) -> Vec<(Key, bool)> {
        let written = self
            .with_config(&key.list, |config| {
                config
                    .release(&key.name)
                    .map(|(_, release)| release.depends_on.clone())
            })
            .unwrap_or_default();
        written
            .iter()
            .filter_map(
                |reference| match depends::resolve(self.tree, &key.list, reference)? {
                    Target::Found {
                        key,
                        parking: false,
                    } => {
                        let closed = self.with_config(&key.list, |config| {
                            config
                                .release(&key.name)
                                .is_some_and(|(_, release)| release.closed.is_some())
                        });
                        Some((key, closed))
                    }
                    _ => None,
                },
            )
            .collect()
    }

    /// Tells whether every piece of work planned in the release `key` is in
    /// the `done` or `dropped` category.
    fn is_delivered(&self, key: &Key) -> bool {
        self.work_by_release()
            .get(key)
            .into_iter()
            .flatten()
            .all(|work| self.category(work).is_some_and(Category::is_closed))
    }

    /// The pieces of work of every declared release: tasks, and stories and
    /// epics not split yet, by their effective release.
    fn work_by_release(&self) -> &HashMap<Key, Vec<&'a Item>> {
        self.work_by_release.get_or_init(|| {
            let mut found: HashMap<Key, Vec<&'a Item>> = HashMap::new();
            for item in &self.tree.items {
                let piece = item.kind == Kind::Task
                    || (matches!(item.kind, Kind::Story | Kind::Epic) && !self.is_split(item));
                if !piece {
                    continue;
                }
                if let Some(key) = self.release_key(item) {
                    found.entry(key).or_default().push(item);
                }
            }
            found
        })
    }

    /// The declared release `item` is planned in, through its story and its
    /// epic; `None` when there is none, or no list of its node declares it.
    fn release_key(&self, item: &'a Item) -> Option<Key> {
        self.with_config(&item.node, |config| {
            let list = config.releases_from.as_ref()?;
            let effective = release::effective(self.tree, item, config)?;
            effective.position?;
            Some(Key::new(list, effective.name))
        })
    }

    /// Runs `read` on the effective configuration of `node`, read once.
    fn with_config<T>(&self, node: &NodePath, read: impl FnOnce(&Effective) -> T) -> T {
        let mut configs = self.configs.borrow_mut();
        let config = configs
            .entry(node.clone())
            .or_insert_with(|| self.tree.configs.effective(node));
        read(config)
    }
}

/// The groups of nodes of a directed graph that lie on a cycle, a node
/// waiting on itself included: its strongly connected components of more
/// than one node, found by Kosaraju's two passes, each sorted, ordered by
/// their first node.
fn cyclic_components(edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let count = edges.len();
    let mut finished: Vec<usize> = Vec::with_capacity(count);
    let mut visited = vec![false; count];
    for start in 0..count {
        if visited[start] {
            continue;
        }
        visited[start] = true;
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        while let Some((node, next)) = stack.pop() {
            if let Some(&target) = edges[node].get(next) {
                stack.push((node, next + 1));
                if !visited[target] {
                    visited[target] = true;
                    stack.push((target, 0));
                }
            } else {
                finished.push(node);
            }
        }
    }
    let mut reverse: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (from, targets) in edges.iter().enumerate() {
        for target in targets {
            reverse[*target].push(from);
        }
    }
    let mut component = vec![usize::MAX; count];
    let mut cyclic = Vec::new();
    for (label, start) in finished.into_iter().rev().enumerate() {
        if component[start] != usize::MAX {
            continue;
        }
        component[start] = label;
        let mut members = vec![start];
        let mut stack = vec![start];
        while let Some(node) = stack.pop() {
            for source in &reverse[node] {
                if component[*source] == usize::MAX {
                    component[*source] = label;
                    members.push(*source);
                    stack.push(*source);
                }
            }
        }
        if members.len() > 1 || edges[start].contains(&start) {
            members.sort_unstable();
            cyclic.push(members);
        }
    }
    cyclic.sort_unstable();
    cyclic
}

/// Unit tests of the rule *Ready*, one case of SPEC.md §1.3 each.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;

    /// An item of node `p` of `kind`'s directory, with `id`, `status` and
    /// extra header lines.
    fn write(repo: &Repo, directory: &str, id: &str, status: &str, extra: &str) {
        repo.write(
            &format!("p/{directory}/{id}-x.md"),
            &format!(
                "---\nariane: 3\nnode: p\nid: {id}\ntitle: {id}\nstatus: {status}\n{extra}---\n"
            ),
        );
    }

    /// The readiness of `p#<id>` in `repo`.
    fn readiness(repo: &Repo, id: &str) -> Readiness {
        let tree = Tree::load(repo.root()).unwrap();
        let reference = format!("p#{id}");
        let item = tree
            .items
            .iter()
            .find(|item| item.reference().as_deref() == Some(reference.as_str()))
            .unwrap();
        Resolver::new(&tree).readiness(item).unwrap()
    }

    /// What holds `p#<id>` back, as `(reference, reason)`.
    fn unmet(repo: &Repo, id: &str) -> Vec<(String, Reason)> {
        readiness(repo, id)
            .unmet
            .into_iter()
            .map(|unmet| (unmet.reference, unmet.reason))
            .collect()
    }

    fn pair(reference: &str, reason: Reason) -> (String, Reason) {
        (reference.to_owned(), reason)
    }

    #[test]
    fn a_task_is_met_once_done_and_not_before() {
        let repo = Repo::new();
        write(&repo, "tasks", "T1", "done", "");
        write(&repo, "tasks", "T2", "in_progress", "");
        write(&repo, "tasks", "T3", "todo", "depends_on: [T1]\n");
        write(&repo, "tasks", "T4", "todo", "depends_on: [T1, T2]\n");
        assert!(readiness(&repo, "T3").ready);
        assert!(readiness(&repo, "T3").unmet.is_empty());
        assert!(!readiness(&repo, "T4").ready);
        assert_eq!(unmet(&repo, "T4"), [pair("p#T2", Reason::NotDone)]);
    }

    #[test]
    fn a_task_inherits_the_dependencies_of_its_story_and_its_epic() {
        let repo = Repo::new();
        write(&repo, "tasks", "T1", "todo", "");
        write(&repo, "tasks", "T2", "todo", "");
        write(&repo, "epics", "E1", "todo", "depends_on: [T2]\n");
        write(
            &repo,
            "stories",
            "S1",
            "todo",
            "parent: E1\ndepends_on: [T1]\n",
        );
        write(&repo, "tasks", "T3", "todo", "parent: S1\n");
        assert_eq!(
            unmet(&repo, "T3"),
            [pair("p#T1", Reason::NotDone), pair("p#T2", Reason::NotDone)]
        );
        assert_eq!(unmet(&repo, "S1").len(), 2);
    }

    #[test]
    fn a_dependency_on_its_own_story_or_epic_holds_nothing_back() {
        let repo = Repo::new();
        write(&repo, "epics", "E1", "todo", "");
        write(&repo, "stories", "S1", "todo", "parent: E1\n");
        write(
            &repo,
            "tasks",
            "T1",
            "todo",
            "parent: S1\ndepends_on: [S1, E1]\n",
        );
        assert!(readiness(&repo, "T1").ready);
    }

    #[test]
    fn a_story_or_an_epic_not_split_is_met_once_done() {
        let repo = Repo::new();
        write(&repo, "stories", "S1", "done", "");
        write(&repo, "epics", "E1", "todo", "");
        write(&repo, "tasks", "T1", "todo", "depends_on: [S1, E1]\n");
        assert_eq!(unmet(&repo, "T1"), [pair("p#E1", Reason::NotDone)]);
    }

    #[test]
    fn a_split_story_is_met_when_its_work_not_dropped_is_done() {
        let repo = Repo::new();
        write(&repo, "stories", "S1", "todo", "");
        write(&repo, "tasks", "T1", "done", "parent: S1\n");
        write(&repo, "tasks", "T2", "dropped", "parent: S1\n");
        write(&repo, "stories", "S2", "done", "");
        write(&repo, "tasks", "T3", "todo", "parent: S2\n");
        write(&repo, "tasks", "T4", "todo", "depends_on: [S1]\n");
        write(&repo, "tasks", "T5", "todo", "depends_on: [S2]\n");
        assert!(readiness(&repo, "T4").ready);
        assert_eq!(unmet(&repo, "T5"), [pair("p#S2", Reason::NotDone)]);
    }

    #[test]
    fn a_split_epic_is_met_when_the_work_of_its_stories_is_done() {
        let repo = Repo::new();
        write(&repo, "epics", "E1", "todo", "");
        write(&repo, "stories", "S1", "todo", "parent: E1\n");
        write(&repo, "tasks", "T1", "done", "parent: S1\n");
        write(&repo, "stories", "S2", "dropped", "parent: E1\n");
        write(&repo, "tasks", "T2", "todo", "parent: S2\n");
        write(&repo, "stories", "S3", "done", "parent: E1\n");
        write(&repo, "tasks", "T3", "todo", "depends_on: [E1]\n");
        assert!(readiness(&repo, "T3").ready);
        write(&repo, "stories", "S4", "todo", "parent: E1\n");
        assert_eq!(unmet(&repo, "T3"), [pair("p#E1", Reason::NotDone)]);
    }

    #[test]
    fn a_dropped_task_story_or_epic_is_never_met() {
        let repo = Repo::new();
        write(&repo, "tasks", "T1", "dropped", "");
        write(&repo, "stories", "S1", "dropped", "");
        write(&repo, "tasks", "T2", "done", "parent: S1\n");
        write(&repo, "epics", "E1", "dropped", "");
        write(&repo, "tasks", "T3", "todo", "depends_on: [T1, S1, E1]\n");
        assert_eq!(
            unmet(&repo, "T3"),
            [
                pair("p#T1", Reason::Dropped),
                pair("p#S1", Reason::Dropped),
                pair("p#E1", Reason::Dropped)
            ]
        );
    }

    #[test]
    fn a_question_is_met_once_answered_or_dropped() {
        let repo = Repo::new();
        write(&repo, "questions", "Q1", "open", "asked_to: [hermes]\n");
        write(&repo, "questions", "Q2", "answered", "asked_to: [hermes]\n");
        write(&repo, "questions", "Q3", "dropped", "asked_to: [hermes]\n");
        write(&repo, "tasks", "T1", "todo", "depends_on: [Q1, Q2, Q3]\n");
        assert_eq!(unmet(&repo, "T1"), [pair("p#Q1", Reason::OpenQuestion)]);
    }

    #[test]
    fn a_missing_item_is_never_met() {
        let repo = Repo::new();
        write(&repo, "tasks", "T1", "todo", "depends_on: [T404, q#T9]\n");
        assert_eq!(
            unmet(&repo, "T1"),
            [
                pair("p#T404", Reason::Missing),
                pair("q#T9", Reason::Missing)
            ]
        );
    }

    #[test]
    fn work_caught_in_a_cycle_is_never_met() {
        let repo = Repo::new();
        write(&repo, "tasks", "T1", "todo", "depends_on: [T2]\n");
        write(&repo, "tasks", "T2", "todo", "depends_on: [T1]\n");
        write(&repo, "tasks", "T3", "todo", "depends_on: [T1]\n");
        write(&repo, "stories", "S1", "todo", "depends_on: [T4]\n");
        write(&repo, "tasks", "T4", "todo", "depends_on: [S1]\n");
        write(&repo, "tasks", "T5", "todo", "parent: S1\n");
        assert_eq!(unmet(&repo, "T1"), [pair("p#T2", Reason::Cycle)]);
        assert_eq!(unmet(&repo, "T3"), [pair("p#T1", Reason::Cycle)]);
        assert_eq!(unmet(&repo, "T4"), [pair("p#S1", Reason::Cycle)]);
        assert_eq!(unmet(&repo, "T5"), [pair("p#T4", Reason::Cycle)]);
    }

    #[test]
    fn a_loop_through_finished_work_is_no_cycle() {
        let repo = Repo::new();
        write(&repo, "tasks", "T1", "done", "depends_on: [T2]\n");
        write(&repo, "tasks", "T2", "done", "depends_on: [T1]\n");
        write(&repo, "tasks", "T3", "todo", "depends_on: [T1]\n");
        assert!(readiness(&repo, "T3").ready);
    }

    /// Releases `1.0`, `2.0` waiting for it and `3.0` waiting for `2.0`,
    /// `1.0` closed when `closed` says so.
    fn releases(repo: &Repo, closed: bool) {
        let closed = if closed {
            "closed = \"2026-11-02\"\n"
        } else {
            ""
        };
        repo.write(
            "p/node.toml",
            &format!(
                "[[release]]\nname = \"1.0\"\n{closed}\n[[release]]\nname = \"2.0\"\ndepends_on = [\"@1.0\"]\n\n[[release]]\nname = \"3.0\"\ndepends_on = [\"@2.0\"]\n"
            ),
        );
    }

    #[test]
    fn work_waits_for_every_release_its_release_waits_for_to_be_delivered() {
        let repo = Repo::new();
        releases(&repo, false);
        write(&repo, "tasks", "T1", "todo", "release: '1.0'\n");
        write(&repo, "tasks", "T2", "done", "release: '2.0'\n");
        write(&repo, "tasks", "T3", "todo", "release: '3.0'\n");
        write(&repo, "tasks", "T4", "todo", "");
        assert!(readiness(&repo, "T1").ready);
        assert_eq!(
            unmet(&repo, "T3"),
            [pair("p@1.0", Reason::ReleaseNotDelivered)]
        );
        assert!(readiness(&repo, "T4").ready);
        write(&repo, "tasks", "T1", "dropped", "release: '1.0'\n");
        assert!(readiness(&repo, "T3").ready);
    }

    #[test]
    fn a_closed_release_is_delivered_whatever_its_work() {
        let repo = Repo::new();
        releases(&repo, true);
        write(&repo, "tasks", "T1", "todo", "release: '1.0'\n");
        write(&repo, "tasks", "T2", "todo", "release: '2.0'\n");
        write(&repo, "tasks", "T3", "todo", "release: '3.0'\n");
        assert!(readiness(&repo, "T2").ready);
        assert_eq!(
            unmet(&repo, "T3"),
            [pair("p@2.0", Reason::ReleaseNotDelivered)]
        );
    }

    #[test]
    fn an_item_that_is_not_work_has_no_readiness() {
        let repo = Repo::new();
        write(&repo, "questions", "Q1", "open", "asked_to: [hermes]\n");
        let tree = Tree::load(repo.root()).unwrap();
        let resolver = Resolver::new(&tree);
        assert!(
            tree.items
                .iter()
                .all(|item| resolver.readiness(item).is_none())
        );
    }

    #[test]
    fn the_forecast_reads_each_dependency_with_its_status() {
        let repo = Repo::new();
        write(&repo, "tasks", "T1", "done", "");
        write(&repo, "tasks", "T2", "dropped", "");
        write(&repo, "tasks", "T3", "todo", "depends_on: [T1, T2, T1]\n");
        let tree = Tree::load(repo.root()).unwrap();
        let item = tree
            .items
            .iter()
            .find(|item| item.id() == Some("T3"))
            .unwrap();
        let found: Vec<(String, Status)> = Resolver::new(&tree)
            .dependencies(item)
            .into_iter()
            .map(|dependency| (dependency.reference, dependency.status))
            .collect();
        assert_eq!(
            found,
            [
                ("p#T1".to_owned(), Status::Met),
                ("p#T2".to_owned(), Status::Unmet(Reason::Dropped))
            ]
        );
    }
}
