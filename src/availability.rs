//! Who holds a task, which tasks must not run at the same time, and whether
//! a task can be taken: the rules *Held*, *Concurrent* and *Available* of
//! SPEC.md §1.3 *Claims and concurrency* (ADR-0042 §2, §3).
//!
//! A task is **held** when it names its holder in `claimed_by`, or when its
//! status is in the `in_progress` category without one. Two distinct tasks
//! are **concurrent** when a zone of one overlaps a zone of the other, or
//! when an `excludes` of either, its story or its epic names the other, its
//! story or its epic. A task is **available** when it is open, ready, free
//! and concurrent with no held task; [`Claims::availability`] gives the first
//! reason that fails, in the order of ADR-0042 §3.
//!
//! Readiness comes from the one resolver of [`crate::ready`], never computed
//! again here.

use std::collections::HashMap;

use serde::Serialize;

use crate::item::Kind;
use crate::node::Category;
use crate::ready::Resolver;
use crate::relations::Index;
use crate::tree::{Item, NodePath, Tree};

/// Where a task stands for whoever looks for work, the first reason that
/// applies (ADR-0042 §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Its status is in the `done` or `dropped` category.
    Closed,
    /// It names its holder in `claimed_by`.
    Claimed,
    /// Its status is in the `in_progress` category, without a holder named.
    InProgress,
    /// Its status is in the `waiting` or `blocked` category, or in none the
    /// workflow knows.
    NotOpen,
    /// A dependency, its story's or its epic's, or a release is not met.
    NotReady,
    /// It is concurrent with a held task.
    Concurrent,
    /// Anyone may take it.
    Available,
}

/// Why two tasks are concurrent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Overlap {
    /// A zone of one overlaps a zone of the other.
    Zone,
    /// An `excludes` names one of them, its story or its epic.
    Pair,
}

/// One held task a task is concurrent with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Concurrence {
    /// `<node>#<id>` of the held task.
    pub reference: String,
    /// Why they are concurrent: by zone first, else by pair.
    pub reason: Overlap,
}

/// Whether a task can be taken, and what it is concurrent with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Availability {
    /// The first reason of ADR-0042 §3 that applies.
    pub availability: State,
    /// The held tasks it is concurrent with, when that is its reason.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub concurrent_with: Vec<Concurrence>,
}

/// The repository a zone lies in.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Place {
    /// A host repository, `<owner>/<repo>`.
    Repository(String),
    /// A bare path of a node without repositories: compared only with the
    /// bare paths of that node.
    Node(NodePath),
}

/// One zone of a task: a directory or a file of a repository, by segments.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Zone {
    /// Where the path is read.
    place: Place,
    /// The path's segments, a trailing `/` dropped.
    segments: Vec<String>,
}

impl Zone {
    /// Tells whether the two zones overlap: same place, and the segments of
    /// one are a prefix of the other's.
    fn overlaps(&self, other: &Zone) -> bool {
        self.place == other.place
            && (self.segments.starts_with(&other.segments)
                || other.segments.starts_with(&self.segments))
    }
}

/// The rules of claims over one loaded tree: the held tasks found once,
/// asked for any task.
pub struct Claims<'t, 'r> {
    /// The tree the items come from.
    tree: &'t Tree,
    /// The rule *Ready*, shared with the caller.
    ready: &'r Resolver<'t>,
    /// Every item with an id, to resolve `excludes`.
    index: Index<'t>,
    /// The held tasks, each with its zones.
    held: Vec<(&'t Item, Vec<Zone>)>,
    /// The repositories of each node read so far.
    repositories: std::cell::RefCell<HashMap<NodePath, Vec<String>>>,
}

impl<'t, 'r> Claims<'t, 'r> {
    /// Finds the held tasks of `tree`, whose readiness `ready` tells.
    pub fn new(tree: &'t Tree, ready: &'r Resolver<'t>) -> Claims<'t, 'r> {
        let mut claims = Claims {
            tree,
            ready,
            index: Index::new(tree),
            held: Vec::new(),
            repositories: std::cell::RefCell::new(HashMap::new()),
        };
        let held: Vec<(&'t Item, Vec<Zone>)> = tree
            .items
            .iter()
            .filter(|item| claims.is_held(item))
            .map(|item| (item, claims.zones(item)))
            .collect();
        claims.held = held;
        claims
    }

    /// Tells whether `item` is a held task.
    pub fn is_held(&self, item: &Item) -> bool {
        item.kind == Kind::Task
            && (item.document.text("claimed_by").is_some()
                || self.category(item) == Some(Category::InProgress))
    }

    /// Whether `item` can be taken; `None` for an item that is not a task.
    pub fn availability(&self, item: &'t Item) -> Option<Availability> {
        if item.kind != Kind::Task {
            return None;
        }
        let state = |availability| Availability {
            availability,
            concurrent_with: Vec::new(),
        };
        let category = self.category(item);
        if category.is_some_and(Category::is_closed) {
            return Some(state(State::Closed));
        }
        if item.document.text("claimed_by").is_some() {
            return Some(state(State::Claimed));
        }
        match category {
            Some(Category::InProgress) => return Some(state(State::InProgress)),
            Some(Category::Backlog | Category::Todo) => {}
            _ => return Some(state(State::NotOpen)),
        }
        if !self.is_ready(item) {
            return Some(state(State::NotReady));
        }
        let concurrent_with = self.concurrent_with(item);
        if !concurrent_with.is_empty() {
            return Some(Availability {
                availability: State::Concurrent,
                concurrent_with,
            });
        }
        Some(state(State::Available))
    }

    /// Tells whether `item` is ready: every dependency met.
    pub fn is_ready(&self, item: &'t Item) -> bool {
        self.ready
            .readiness(item)
            .is_none_or(|readiness| readiness.ready)
    }

    /// The held tasks other than `item` it is concurrent with, in tree
    /// order, by zone when their zones overlap, else by pair.
    pub fn concurrent_with(&self, item: &'t Item) -> Vec<Concurrence> {
        let zones = self.zones(item);
        self.held
            .iter()
            .filter(|(held, _)| !std::ptr::eq(*held, item))
            .filter_map(|(held, held_zones)| {
                let reason = if zones
                    .iter()
                    .any(|zone| held_zones.iter().any(|other| zone.overlaps(other)))
                {
                    Overlap::Zone
                } else if self.paired(item, held) {
                    Overlap::Pair
                } else {
                    return None;
                };
                Some(Concurrence {
                    reference: held.reference()?,
                    reason,
                })
            })
            .collect()
    }

    /// Every open task of the tree other than `item`, held or not and not
    /// archived, that is concurrent with it, in tree order, with the reason:
    /// what the page of a task shows, where [`Claims::concurrent_with`]
    /// keeps only the held ones that stop it. Empty for an item that is not a
    /// task.
    pub fn concurrences(&self, item: &'t Item) -> Vec<(&'t Item, Overlap)> {
        if item.kind != Kind::Task {
            return Vec::new();
        }
        let zones = self.zones(item);
        self.tree
            .items
            .iter()
            .filter(|other| {
                other.kind == Kind::Task
                    && !other.archived
                    && !std::ptr::eq(*other, item)
                    && !self.category(other).is_some_and(Category::is_closed)
            })
            .filter_map(|other| {
                let other_zones = self.zones(other);
                if zones
                    .iter()
                    .any(|zone| other_zones.iter().any(|theirs| zone.overlaps(theirs)))
                {
                    Some((other, Overlap::Zone))
                } else if self.paired(item, other) {
                    Some((other, Overlap::Pair))
                } else {
                    None
                }
            })
            .collect()
    }

    /// The category of `item`'s status in its node's workflow, if known.
    fn category(&self, item: &Item) -> Option<Category> {
        self.tree
            .configs
            .category(&item.node, item.document.text("status")?)
    }

    /// The zones of `item`'s `touches`, an entry that is not a valid path
    /// left out (`doctor` reports it). A bare path lies in the node's only
    /// repository; in each of them where the node has several, so that an
    /// ambiguous entry errs towards an overlap; within the node where it has
    /// none.
    fn zones(&self, item: &Item) -> Vec<Zone> {
        let mut zones = Vec::new();
        for raw in item.document.texts("touches") {
            let Some((repository, segments)) = parse_touch(raw) else {
                continue;
            };
            let places = match repository {
                Some(repository) => vec![Place::Repository(repository.to_owned())],
                None => {
                    let repositories = self.repositories_of(&item.node);
                    if repositories.is_empty() {
                        vec![Place::Node(item.node.clone())]
                    } else {
                        repositories.into_iter().map(Place::Repository).collect()
                    }
                }
            };
            zones.extend(places.into_iter().map(|place| Zone {
                place,
                segments: segments.clone(),
            }));
        }
        zones
    }

    /// The repositories of `node`, its own or its nearest ancestor's.
    fn repositories_of(&self, node: &NodePath) -> Vec<String> {
        self.repositories
            .borrow_mut()
            .entry(node.clone())
            .or_insert_with(|| {
                crate::host::repositories_of(self.tree, node)
                    .map(|(repositories, _)| repositories.to_vec())
                    .unwrap_or_default()
            })
            .clone()
    }

    /// `item`, its story and its epic.
    fn scope(&self, item: &'t Item) -> Vec<&'t Item> {
        let (story, epic) = self.ready.containers(item);
        [Some(item), story, epic].into_iter().flatten().collect()
    }

    /// Tells whether an `excludes` of `a`, its story or its epic names `b`,
    /// its story or its epic, or the other way round. An entry naming the
    /// holder's own scope, or written on a container of the other task, is
    /// left out: an item never excludes itself, its story or epic, nor a task
    /// under it.
    fn paired(&self, a: &'t Item, b: &'t Item) -> bool {
        let (scope_a, scope_b) = (self.scope(a), self.scope(b));
        self.names(&scope_a, &scope_b) || self.names(&scope_b, &scope_a)
    }

    /// Tells whether an item of `from` excludes an item of `to`, under the
    /// restrictions of [`Claims::paired`].
    fn names(&self, from: &[&'t Item], to: &[&'t Item]) -> bool {
        let within = |list: &[&Item], item: &Item| list.iter().any(|one| std::ptr::eq(*one, item));
        from.iter().any(|holder| {
            !within(to, holder)
                && holder.document.texts("excludes").into_iter().any(|raw| {
                    self.index
                        .resolve(raw, &holder.node)
                        .is_some_and(|target| within(to, target) && !within(from, target))
                })
        })
    }
}

/// Reads one `touches` entry: `<path>` or `<owner>/<repo>:<path>`, the path
/// without a leading `/`, an empty, `.` or `..` segment, nor a `\`; a
/// trailing `/` is allowed. `None` for anything else.
pub fn parse_touch(raw: &str) -> Option<(Option<&str>, Vec<String>)> {
    let (repository, path) = match raw.split_once(':') {
        Some((repository, path)) if crate::host::is_repository(repository) => {
            (Some(repository), path)
        }
        Some(_) => return None,
        None => (None, raw),
    };
    let path = path.strip_suffix('/').unwrap_or(path);
    if path.is_empty() || path.contains('\\') {
        return None;
    }
    let segments: Vec<String> = path.split('/').map(str::to_owned).collect();
    segments
        .iter()
        .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
        .then_some((repository, segments))
}

/// Unit tests of held tasks, zones, pairs and availability.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;

    fn task(node: &str, id: &str, extra: &str) -> String {
        format!("---\nariane: 3\nnode: {node}\nid: {id}\ntitle: {id}\nstatus: todo\n{extra}---\n")
    }

    fn availability(repo: &Repo, reference: &str) -> Availability {
        let tree = Tree::load(repo.root()).unwrap();
        let ready = Resolver::new(&tree);
        let claims = Claims::new(&tree, &ready);
        let item = crate::show::find(&tree, reference, None).unwrap();
        claims.availability(item).unwrap()
    }

    fn state(repo: &Repo, reference: &str) -> State {
        availability(repo, reference).availability
    }

    #[test]
    fn the_first_failing_reason_is_given_in_the_order_of_the_adr() {
        let repo = Repo::new();
        repo.write("p/node.toml", "[people.daedalus]\nname = \"D\"\n")
            .write("p/tasks/T1-a.md", &task("p", "T1", ""))
            .write(
                "p/tasks/T2-a.md",
                &task("p", "T2", "").replace("todo", "done"),
            )
            .write(
                "p/tasks/T3-a.md",
                &task("p", "T3", "claimed_by: daedalus\n"),
            )
            .write(
                "p/tasks/T4-a.md",
                &task("p", "T4", "").replace("todo", "in_progress"),
            )
            .write(
                "p/tasks/T5-a.md",
                &task("p", "T5", "waiting_for: [daedalus]\n").replace("todo", "waiting"),
            )
            .write(
                "p/tasks/T6-a.md",
                &task("p", "T6", "").replace("todo", "blocked"),
            )
            .write("p/tasks/T7-a.md", &task("p", "T7", "depends_on: [T1]\n"))
            .write(
                "p/tasks/T8-a.md",
                &task("p", "T8", "").replace("todo", "backlog"),
            )
            .write(
                "p/tasks/T9-a.md",
                &task("p", "T9", "claimed_by: daedalus\n").replace("todo", "done"),
            );
        assert_eq!(state(&repo, "p#T1"), State::Available);
        assert_eq!(state(&repo, "p#T2"), State::Closed);
        assert_eq!(state(&repo, "p#T3"), State::Claimed);
        assert_eq!(state(&repo, "p#T4"), State::InProgress);
        assert_eq!(state(&repo, "p#T5"), State::NotOpen);
        assert_eq!(state(&repo, "p#T6"), State::NotOpen);
        assert_eq!(state(&repo, "p#T7"), State::NotReady);
        assert_eq!(state(&repo, "p#T8"), State::Available);
        assert_eq!(state(&repo, "p#T9"), State::Closed);
    }

    #[test]
    fn zones_overlap_segment_by_segment_in_the_same_repository_only() {
        let repo = Repo::new();
        repo.write("p/node.toml", "repositories = [\"acme/web\"]\n")
            .write("q/node.toml", "repositories = [\"acme/api\"]\n")
            .write(
                "p/tasks/T1-a.md",
                &task("p", "T1", "touches: [src/api]\n").replace("todo", "in_progress"),
            )
            .write(
                "p/tasks/T2-a.md",
                &task("p", "T2", "touches: [src/api/x.rs]\n"),
            )
            .write("p/tasks/T3-a.md", &task("p", "T3", "touches: [src/apix]\n"))
            .write(
                "p/tasks/T4-a.md",
                &task("p", "T4", "touches: ['src/api/']\n"),
            )
            .write("q/tasks/T5-a.md", &task("q", "T5", "touches: [src/api]\n"))
            .write(
                "q/tasks/T6-a.md",
                &task("q", "T6", "touches: ['acme/web:src']\n"),
            )
            .write(
                "p/tasks/T7-a.md",
                &task("p", "T7", "touches: [Cargo.toml]\n"),
            );
        let concurrent = availability(&repo, "p#T2");
        assert_eq!(concurrent.availability, State::Concurrent);
        assert_eq!(
            concurrent.concurrent_with,
            vec![Concurrence {
                reference: "p#T1".to_owned(),
                reason: Overlap::Zone
            }]
        );
        assert_eq!(state(&repo, "p#T3"), State::Available);
        assert_eq!(state(&repo, "p#T4"), State::Concurrent);
        assert_eq!(state(&repo, "q#T5"), State::Available);
        assert_eq!(state(&repo, "q#T6"), State::Concurrent);
        assert_eq!(state(&repo, "p#T7"), State::Available);
    }

    #[test]
    fn bare_paths_of_nodes_without_repositories_compare_within_their_node() {
        let repo = Repo::new();
        repo.write(
            "p/tasks/T1-a.md",
            &task("p", "T1", "touches: [src]\nclaimed_by: agent:s1\n")
                .replace("todo", "in_progress"),
        )
        .write("p/tasks/T2-a.md", &task("p", "T2", "touches: [src/a]\n"))
        .write("q/tasks/T3-a.md", &task("q", "T3", "touches: [src/a]\n"));
        assert_eq!(state(&repo, "p#T2"), State::Concurrent);
        assert_eq!(state(&repo, "q#T3"), State::Available);
    }

    #[test]
    fn a_bare_path_in_a_node_with_several_repositories_overlaps_in_each() {
        let repo = Repo::new();
        repo.write(
            "p/node.toml",
            "repositories = [\"acme/web\", \"acme/api\"]\n",
        )
        .write(
            "p/tasks/T1-a.md",
            &task("p", "T1", "touches: ['acme/api:src/x']\n").replace("todo", "in_progress"),
        )
        .write("p/tasks/T2-a.md", &task("p", "T2", "touches: [src]\n"));
        assert_eq!(state(&repo, "p#T2"), State::Concurrent);
    }

    #[test]
    fn excludes_is_read_both_ways_and_through_stories_and_epics() {
        let repo = Repo::new();
        repo.write(
            "p/epics/E1-e.md",
            "---\nariane: 3\nnode: p\nid: E1\ntitle: E\nstatus: todo\nexcludes: [T9]\n---\n",
        )
        .write(
            "p/stories/S1-s.md",
            "---\nariane: 3\nnode: p\nid: S1\ntitle: S\nstatus: todo\nparent: E1\n---\n",
        )
        .write(
            "p/stories/S2-s.md",
            "---\nariane: 3\nnode: p\nid: S2\ntitle: S\nstatus: todo\n---\n",
        )
        .write("p/tasks/T1-a.md", &task("p", "T1", "parent: S1\n"))
        .write(
            "p/tasks/T2-a.md",
            &task("p", "T2", "excludes: [T3]\n").replace("todo", "in_progress"),
        )
        .write("p/tasks/T3-a.md", &task("p", "T3", ""))
        .write(
            "p/tasks/T4-a.md",
            &task("p", "T4", "parent: S2\nexcludes: [S1]\n"),
        )
        .write(
            "p/tasks/T9-a.md",
            &task("p", "T9", "").replace("todo", "in_progress"),
        );
        let paired = availability(&repo, "p#T3");
        assert_eq!(
            paired.concurrent_with,
            vec![Concurrence {
                reference: "p#T2".to_owned(),
                reason: Overlap::Pair
            }]
        );
        assert_eq!(state(&repo, "p#T1"), State::Concurrent);
        assert_eq!(state(&repo, "p#T4"), State::Available);
    }

    #[test]
    fn a_story_excluding_its_own_task_pairs_nothing() {
        let repo = Repo::new();
        repo.write(
            "p/stories/S1-s.md",
            "---\nariane: 3\nnode: p\nid: S1\ntitle: S\nstatus: todo\nexcludes: [T2, S1]\n---\n",
        )
        .write("p/tasks/T1-a.md", &task("p", "T1", "parent: S1\n"))
        .write(
            "p/tasks/T2-a.md",
            &task("p", "T2", "parent: S1\n").replace("todo", "in_progress"),
        );
        assert_eq!(state(&repo, "p#T1"), State::Available);
    }

    #[test]
    fn a_held_task_is_never_concurrent_with_itself() {
        let repo = Repo::new();
        repo.write(
            "p/tasks/T1-a.md",
            &task(
                "p",
                "T1",
                "touches: [src]\nwaiting_for: [x]\nclaimed_by: agent:s1\n",
            )
            .replace("todo", "waiting"),
        );
        let tree = Tree::load(repo.root()).unwrap();
        let ready = Resolver::new(&tree);
        let claims = Claims::new(&tree, &ready);
        let item = crate::show::find(&tree, "p#T1", None).unwrap();
        assert!(claims.concurrent_with(item).is_empty());
        assert!(claims.is_held(item));
    }

    #[test]
    fn touches_entries_are_read_as_paths_of_one_repository() {
        assert_eq!(
            parse_touch("acme/web:src/api/"),
            Some((Some("acme/web"), vec!["src".to_owned(), "api".to_owned()]))
        );
        assert_eq!(
            parse_touch("Cargo.toml"),
            Some((None, vec!["Cargo.toml".to_owned()]))
        );
        for invalid in [
            "/src",
            "src//a",
            "src/../a",
            "./src",
            "a\\b",
            "",
            "web:src",
            "acme/web:",
        ] {
            assert_eq!(parse_touch(invalid), None, "{invalid}");
        }
    }
}
