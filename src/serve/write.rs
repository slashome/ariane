//! Edits of item headers requested by the interface (ADR-0012, "Writing").
//!
//! The interface may change eight keys of an item — `status`, `size`, `impact`,
//! `priority`, `release` (a release of the node's effective list, on an epic,
//! a story or a task, checked by [`crate::release::declare::check_assignable`]),
//! and the keys of waiting `waiting_for` (a list of the node's people),
//! `waiting_on`, `waiting_since` — and the body, nothing else. A status in the
//! `waiting` category needs someone to wait for; leaving that category removes
//! the keys of waiting. A status entering the `done` category writes today's
//! date in `closed`, leaving that category removes it ([`closed::settle`],
//! ADR-0027). A task's status entering the `backlog`, `todo`, `done` or
//! `dropped` category removes its `claimed_by` ([`crate::claim::settle`],
//! ADR-0042 §4), the kanban's drop included. Every change carries the value the browser
//! last saw (`from`) next to the value it wants (`to`): when the file on disk no
//! longer holds `from`, the whole edit is refused with the current values, and
//! nothing is merged. Values are checked against the schema vocabularies and,
//! for `status`, against the node's effective workflow (SPEC §1.5). The file is
//! rewritten through [`item::render`], the writer the CLI uses: unknown and
//! custom keys keep their place, the body is kept byte for byte, a new core key
//! lands at its canonical position (SPEC §1.3).
//!
//! `POST /api/items/rank` places an item in the manual order of its node and
//! kind ([`rank`]), through the planner of `ariane rank` (ADR-0022), with the
//! status change of the same gesture when it carries one. The ranks the
//! browser saw are compared with the files, as `from` is for an edit.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value as Json;
use yaml_serde::{Mapping, Value};

use crate::closed;
use crate::estimate::sizes_list;
use crate::item::{self, Document, Header, Kind};
use crate::node::Category;
use crate::rank;
use crate::schema::{self, LEVELS, REFLEXION_STATUSES, SIZES, WAITING_REASONS};
use crate::tree::{Item, Tree};

/// The keys the interface is allowed to change.
pub const EDITABLE: [&str; 9] = [
    "body",
    "status",
    "size",
    "impact",
    "priority",
    "release",
    "waiting_for",
    "waiting_on",
    "waiting_since",
];

/// The keys that only mean something while the item waits.
const WAITING_KEYS: [&str; 3] = ["waiting_for", "waiting_on", "waiting_since"];

/// One requested change: the value the client saw and the value it wants.
/// `null` on either side means "absent".
#[derive(Debug, Clone, Deserialize)]
pub struct Change {
    /// The value the client believes the file holds.
    pub from: Json,
    /// The value to write; `null` removes the key.
    pub to: Json,
}

/// The body of `PATCH /api/items`.
#[derive(Debug, Deserialize)]
pub struct Patch {
    /// Repository-relative path of the item, as `/api/items` gives it.
    pub path: String,
    /// The changes, keyed by header key.
    pub changes: BTreeMap<String, Change>,
}

/// Why an edit was refused, each variant mapping to one HTTP status.
#[derive(Debug, PartialEq)]
pub enum Refusal {
    /// The request names no item, or a key that cannot be edited: `400`.
    BadRequest(String),
    /// The file changed since the client read it: `409`, with the current
    /// value of every requested key.
    Conflict(BTreeMap<String, Json>),
    /// The requested value is not allowed: `422`.
    Invalid(String),
    /// The file could not be read or written: `500`.
    Failed(String),
}

/// Applies `patch` to the item file it names and returns that file's path.
///
/// The file is read again from disk rather than trusted from `tree`, so the
/// concurrency check compares against what is really there. `tree` only says
/// which files are items, their kind and their node's workflow.
///
/// # Errors
///
/// Returns a [`Refusal`] and writes nothing when the item is unknown, a key is
/// not editable, a `from` is stale, a `to` is invalid, or the file cannot be
/// read or rewritten.
pub fn apply(tree: &Tree, patch: &Patch) -> Result<std::path::PathBuf, Refusal> {
    let item = find(tree, &patch.path)?;
    if patch.changes.is_empty() {
        return Err(Refusal::BadRequest("no change requested".to_owned()));
    }
    if let Some(key) = patch
        .changes
        .keys()
        .find(|key| !EDITABLE.contains(&key.as_str()))
    {
        return Err(Refusal::BadRequest(format!(
            "`{key}` cannot be edited from the interface; editable keys are {}",
            EDITABLE.join(", ")
        )));
    }
    let text = std::fs::read_to_string(&item.file)
        .map_err(|error| Refusal::Failed(format!("reading {}: {error}", patch.path)))?;
    let document = Document::parse(&text);
    let Header::Present(mut header) = document.header else {
        return Err(Refusal::Invalid(
            "the item has no versioned header; run `ariane migrate` first".to_owned(),
        ));
    };
    check_fresh(&header, &document.body, &patch.changes)?;
    let before = category(tree, item, &header);
    let mut body = document.body.clone();
    for (key, change) in &patch.changes {
        if key == "body" {
            match &change.to {
                Json::String(text) => body.clone_from(text),
                _ => return Err(Refusal::Invalid("`body` must be a string".to_owned())),
            }
            continue;
        }
        let wanted = wanted(key, &change.to)?;
        validate(tree, item, key, wanted.as_ref())?;
        item::set_key(&mut header, key, wanted);
    }
    settle_waiting(tree, item, &mut header)?;
    if patch.changes.contains_key("status") {
        let after = category(tree, item, &header);
        if closed::applies_to(item.kind) {
            closed::settle(&mut header, before, after, &closed::today());
        }
        if item.kind == Kind::Task {
            crate::claim::settle(&mut header, after);
        }
    }
    let rewritten = item::render(&header, &body)
        .map_err(|error| Refusal::Failed(format!("rendering {}: {error}", patch.path)))?;
    std::fs::write(&item.file, rewritten)
        .map_err(|error| Refusal::Failed(format!("writing {}: {error}", patch.path)))?;
    Ok(item.file.clone())
}

/// Where `POST /api/items/rank` places an item.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// Right before the item `other` names.
    Before,
    /// Right after the item `other` names.
    After,
    /// First of its node and kind.
    Top,
    /// After the last ranked item.
    Bottom,
    /// Back among the unranked items.
    Clear,
}

/// The body of `POST /api/items/rank`.
#[derive(Debug, Deserialize)]
pub struct Move {
    /// Repository-relative path of the item to place.
    pub path: String,
    /// Where to place it.
    pub place: Place,
    /// The item it is placed before or after, by path.
    #[serde(default)]
    pub other: Option<String>,
    /// The ranks the client saw, by path, `null` for an unranked item: the
    /// moved item and its new neighbours at least.
    #[serde(default)]
    pub seen: BTreeMap<String, Option<i64>>,
    /// A status change made by the same gesture, such as a drop into another
    /// kanban column.
    #[serde(default)]
    pub status: Option<Change>,
}

/// Places the item `request` names in the manual order of its node and kind,
/// after applying its status change if it carries one, and returns the paths
/// of the items rewritten.
///
/// The ranks are planned before anything is written, so a refused move writes
/// nothing. The ranks in `seen` are compared with the files on disk: if one
/// changed, the move is refused with the current ranks.
///
/// # Errors
///
/// Returns a [`Refusal`]: an unknown path or a missing `other` (`400`), a
/// stale `seen` or `status.from` (`409`), a move across nodes or kinds, onto
/// an archive or a ressource, or a status outside the workflow (`422`), a file
/// that cannot be read or written (`500`).
pub fn rank(tree: &Tree, request: &Move) -> Result<Vec<std::path::PathBuf>, Refusal> {
    let moved = find(tree, &request.path)?;
    let other = match (request.place, &request.other) {
        (Place::Before | Place::After, Some(path)) => Some(find(tree, path)?),
        (Place::Before | Place::After, None) => {
            return Err(Refusal::BadRequest(
                "`before` and `after` need `other`".to_owned(),
            ));
        }
        _ => None,
    };
    let target = match (request.place, other) {
        (Place::Before, Some(other)) => rank::Target::Before(other),
        (Place::After, Some(other)) => rank::Target::After(other),
        (Place::Top, _) => rank::Target::Top,
        (Place::Bottom, _) => rank::Target::Bottom,
        _ => rank::Target::Clear,
    };
    check_seen(tree, &request.seen)?;
    let changes =
        rank::plan(tree, moved, target).map_err(|error| Refusal::Invalid(format!("{error:#}")))?;
    let mut written = Vec::new();
    if let Some(status) = &request.status {
        let patch = Patch {
            path: request.path.clone(),
            changes: BTreeMap::from([(
                "status".to_owned(),
                Change {
                    from: status.from.clone(),
                    to: status.to.clone(),
                },
            )]),
        };
        written.push(apply(tree, &patch)?);
    }
    rank::write(&changes).map_err(|error| Refusal::Failed(format!("{error:#}")))?;
    written.extend(changes.iter().map(|change| change.item.file.clone()));
    written.dedup();
    Ok(written)
}

/// Refuses the move when a rank the client saw is no longer the one on disk.
fn check_seen(tree: &Tree, seen: &BTreeMap<String, Option<i64>>) -> Result<(), Refusal> {
    let mut current = BTreeMap::new();
    for path in seen.keys() {
        let item = find(tree, path)?;
        let text = std::fs::read_to_string(&item.file)
            .map_err(|error| Refusal::Failed(format!("reading {path}: {error}")))?;
        current.insert(path.clone(), Document::parse(&text).integer("rank"));
    }
    if current
        .iter()
        .any(|(path, rank)| seen.get(path) != Some(rank))
    {
        return Err(Refusal::Conflict(
            current
                .into_iter()
                .map(|(path, rank)| (path, rank.map_or(Json::Null, Json::from)))
                .collect(),
        ));
    }
    Ok(())
}

/// Finds the item whose repository-relative path is `path`.
///
/// Only files the tree already lists as items qualify, which rules out any path
/// outside `tree/`, a `..` escape, or a non-item file such as `README.md`.
fn find<'a>(tree: &'a Tree, path: &str) -> Result<&'a Item, Refusal> {
    tree.items
        .iter()
        .find(|item| item.relative == Path::new(path))
        .ok_or_else(|| Refusal::BadRequest(format!("`{path}` is not an item of the tree")))
}

/// Refuses the whole edit when any requested key no longer holds its `from`.
fn check_fresh(
    header: &Mapping,
    body: &str,
    changes: &BTreeMap<String, Change>,
) -> Result<(), Refusal> {
    let current: BTreeMap<String, Json> = changes
        .keys()
        .map(|key| {
            let value = if key == "body" {
                Json::String(body.to_owned())
            } else {
                current(header, key)
            };
            (key.clone(), value)
        })
        .collect();
    let stale = changes
        .iter()
        .any(|(key, change)| current[key] != change.from);
    if stale {
        Err(Refusal::Conflict(current))
    } else {
        Ok(())
    }
}

/// The category of the status `header` carries, in the item's node workflow.
fn category(tree: &Tree, item: &Item, header: &Mapping) -> Option<Category> {
    let effective = tree.configs.effective(&item.node);
    header
        .get("status")
        .and_then(Value::as_str)
        .and_then(|status| effective.status(status))
        .map(|status| status.category)
}

/// After the changes: an item whose status is in the `waiting` category must
/// name someone in `waiting_for`; an item whose status is in another category
/// loses the keys of waiting, which no longer mean anything.
fn settle_waiting(tree: &Tree, item: &Item, header: &mut Mapping) -> Result<(), Refusal> {
    if item.kind == Kind::Reflexion {
        return Ok(());
    }
    let category = category(tree, item, header);
    if category == Some(Category::Waiting) {
        let named = header
            .get("waiting_for")
            .and_then(Value::as_sequence)
            .is_some_and(|list| !list.is_empty());
        if !named {
            return Err(Refusal::Invalid(
                "a waiting item needs `waiting_for`: who does it wait for?".to_owned(),
            ));
        }
    } else if category.is_some() {
        for key in WAITING_KEYS {
            header.shift_remove(key);
        }
    }
    Ok(())
}

/// The value a header key holds, as JSON: a string, a list of strings, a
/// size as the number it stands for, as `/api/items` gives it, or `null` when
/// absent.
///
/// Any other value (which `doctor` would already flag) is shown as its YAML
/// text, so that the client can still send it back as `from`.
fn current(header: &Mapping, key: &str) -> Json {
    match header.get(key) {
        None | Some(Value::Null) => Json::Null,
        Some(value) if key == "size" && schema::read_size(value).is_some() => {
            Json::from(schema::read_size(value))
        }
        Some(Value::String(text)) => Json::String(text.clone()),
        Some(Value::Sequence(list)) if list.iter().all(Value::is_string) => Json::Array(
            list.iter()
                .filter_map(Value::as_str)
                .map(|entry| Json::String(entry.to_owned()))
                .collect(),
        ),
        Some(other) => Json::String(
            yaml_serde::to_string(other)
                .unwrap_or_default()
                .trim()
                .to_owned(),
        ),
    }
}

/// Reads a `to` value as the YAML value to write: a string, a list of strings
/// for `waiting_for`, an integer out of the sizes for `size`, or `None` for
/// `null` or an empty list; anything else is refused.
fn wanted(key: &str, to: &Json) -> Result<Option<Value>, Refusal> {
    match (key, to) {
        (_, Json::Null) => Ok(None),
        ("size", Json::Number(number)) => number
            .as_u64()
            .filter(|size| SIZES.contains(size))
            .map(|size| Some(Value::from(size)))
            .ok_or_else(|| {
                Refusal::Invalid(format!("`size: {number}` is outside {}", sizes_list()))
            }),
        ("size", _) => Err(Refusal::Invalid(format!(
            "`size` must be a number out of {}, or null",
            sizes_list()
        ))),
        ("waiting_for", Json::Array(list)) => {
            let handles: Option<Vec<Value>> = list
                .iter()
                .map(|entry| entry.as_str().map(|text| Value::String(text.to_owned())))
                .collect();
            match handles {
                Some(handles) if handles.is_empty() => Ok(None),
                Some(handles) => Ok(Some(Value::Sequence(handles))),
                None => Err(Refusal::Invalid(
                    "`waiting_for` must be a list of handles".to_owned(),
                )),
            }
        }
        ("waiting_for", _) => Err(Refusal::Invalid(
            "`waiting_for` must be a list of handles or null".to_owned(),
        )),
        (_, Json::String(text)) => Ok(Some(Value::String(text.clone()))),
        _ => Err(Refusal::Invalid(format!(
            "`{key}` must be a string or null"
        ))),
    }
}

/// Checks a wanted value against the schema and, for `status` and `release`,
/// the node's workflow and release list; a `size` is checked as it is read.
///
/// A status is required on tasks, stories, backlog items and reflexions, so it
/// cannot be removed there; a ressource carries none (SPEC §1.3).
fn validate(tree: &Tree, item: &Item, key: &str, wanted: Option<&Value>) -> Result<(), Refusal> {
    if key == "size" {
        return Ok(());
    }
    if key == "waiting_for" {
        let people = tree.configs.effective(&item.node).people;
        let unknown: Vec<&str> = wanted
            .and_then(Value::as_sequence)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|handle| !people.contains_key(*handle))
            .collect();
        return if unknown.is_empty() {
            Ok(())
        } else {
            Err(Refusal::Invalid(format!(
                "not declared under `[people]` of `{}`: {}",
                item.node,
                unknown.join(", ")
            )))
        };
    }
    let wanted = wanted.and_then(Value::as_str);
    if key == "release" {
        return crate::release::declare::check_assignable(tree, item, wanted)
            .map_err(|refusal| Refusal::Invalid(refusal.to_string()));
    }
    if key == "waiting_since" {
        return match wanted {
            Some(date) if !schema::is_date(date) => Err(Refusal::Invalid(format!(
                "`waiting_since: {date}` is not a YYYY-MM-DD date"
            ))),
            _ => Ok(()),
        };
    }
    let allowed: Vec<String> = match key {
        "impact" | "priority" => LEVELS.iter().map(|value| (*value).to_owned()).collect(),
        "waiting_on" => WAITING_REASONS
            .iter()
            .map(|value| (*value).to_owned())
            .collect(),
        _ => return validate_status(tree, item, wanted),
    };
    match wanted {
        Some(value) if !allowed.iter().any(|allowed| allowed == value) => Err(Refusal::Invalid(
            format!("`{key}: {value}` is outside {}", allowed.join(", ")),
        )),
        _ => Ok(()),
    }
}

/// Checks a wanted `status` for the item's kind and node.
fn validate_status(tree: &Tree, item: &Item, wanted: Option<&str>) -> Result<(), Refusal> {
    let requirement = schema::core_key("status").map(|key| key.requirement_for(item.kind));
    let Some(status) = wanted else {
        return match requirement {
            Some(schema::Requirement::Must) => Err(Refusal::Invalid(
                "a status is required on this kind of item".to_owned(),
            )),
            _ => Ok(()),
        };
    };
    if requirement == Some(schema::Requirement::MustNot) {
        return Err(Refusal::Invalid("a ressource carries no status".to_owned()));
    }
    let allowed: Vec<String> = if item.kind == Kind::Reflexion {
        REFLEXION_STATUSES
            .iter()
            .map(|value| (*value).to_owned())
            .collect()
    } else {
        tree.configs
            .effective(&item.node)
            .workflow
            .into_iter()
            .map(|status| status.id)
            .collect()
    };
    if allowed.iter().any(|allowed| allowed == status) {
        Ok(())
    } else {
        Err(Refusal::Invalid(format!(
            "`status: {status}` is not in the workflow of `{}` ({})",
            item.node,
            allowed.join(", ")
        )))
    }
}

/// Unit tests of header edits, against fixture repositories.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;
    use serde_json::json;

    /// A node with a workflow, a task with a custom key, a reflexion, a ressource.
    fn sample() -> Repo {
        let repo = Repo::new();
        repo.write(
            "p/node.toml",
            "[[workflow]]\nid = \"a-faire\"\nlabel = \"À faire\"\ncategory = \"todo\"\n\n[[workflow]]\nid = \"valide\"\nlabel = \"Validé\"\ncategory = \"done\"\n",
        )
        .write(
            "p/tasks/T001-a.md",
            "---\nariane: 3\nnode: p\nid: T001\ntitle: A\nstatus: a-faire\nrelease: '1.0'\nmod: Forge\n---\n# A\n\nBody  with  spaces\n",
        )
        .write(
            "p/reflexions/R001-r.md",
            "---\nariane: 3\nnode: p\nid: R001\ntitle: R\nstatus: open\n---\n# R\n",
        )
        .write(
            "p/ressources/D001-d.md",
            "---\nariane: 3\nnode: p\nid: D001\ntitle: D\n---\n# D\n",
        );
        repo
    }

    #[test]
    fn waiting_needs_known_people_and_leaving_it_clears_its_keys() {
        let repo = Repo::new();
        repo.write("w/node.toml", "[people.apollo]\nname = \"Apollo\"\n")
            .write(
                "w/tasks/T1-a.md",
                "---\nariane: 3\nnode: w\nid: T1\ntitle: A\nstatus: in_progress\n---\n# A\n",
            );
        let path = "tree/w/tasks/T1-a.md";
        let tree = Tree::load(repo.root()).unwrap();
        let alone = patch(path, &[("status", json!("in_progress"), json!("waiting"))]);
        assert!(matches!(apply(&tree, &alone), Err(Refusal::Invalid(_))));
        let stranger = patch(
            path,
            &[
                ("status", json!("in_progress"), json!("waiting")),
                ("waiting_for", json!(null), json!(["nobody"])),
            ],
        );
        assert!(
            matches!(apply(&tree, &stranger), Err(Refusal::Invalid(message)) if message.contains("nobody"))
        );
        let wait = patch(
            path,
            &[
                ("status", json!("in_progress"), json!("waiting")),
                ("waiting_for", json!(null), json!(["apollo"])),
                ("waiting_on", json!(null), json!("review")),
                ("waiting_since", json!(null), json!("2026-10-23")),
            ],
        );
        apply(&tree, &wait).unwrap();
        let text = std::fs::read_to_string(repo.root().join(path)).unwrap();
        assert!(text.contains("status: waiting\nwaiting_for:\n- apollo\nwaiting_on: review\nwaiting_since: 2026-10-23\n"), "{text}");
        let tree = Tree::load(repo.root()).unwrap();
        let resume = patch(path, &[("status", json!("waiting"), json!("todo"))]);
        apply(&tree, &resume).unwrap();
        let text = std::fs::read_to_string(repo.root().join(path)).unwrap();
        assert!(!text.contains("waiting"), "{text}");
        let tree = Tree::load(repo.root()).unwrap();
        let stale = patch(
            path,
            &[("waiting_for", json!(["apollo"]), json!(["apollo"]))],
        );
        assert!(matches!(apply(&tree, &stale), Err(Refusal::Conflict(_))));
    }

    #[test]
    fn a_status_change_keeps_a_claim_in_progress_waiting_or_blocked_and_ends_it_elsewhere() {
        let repo = Repo::new();
        repo.write("w/node.toml", "[people.apollo]\nname = \"Apollo\"\n")
            .write(
                "w/tasks/T1-a.md",
                "---\nariane: 3\nnode: w\nid: T1\ntitle: A\nstatus: in_progress\nclaimed_by: agent:s1\n---\n# A\n",
            );
        let path = "tree/w/tasks/T1-a.md";
        let step = |from: &str, to: &str, extra: &[(&str, Json, Json)]| {
            let tree = Tree::load(repo.root()).unwrap();
            let mut changes = vec![("status", json!(from), json!(to))];
            changes.extend(extra.iter().cloned());
            apply(&tree, &patch(path, &changes)).unwrap();
            std::fs::read_to_string(repo.root().join(path)).unwrap()
        };
        let waiting = step(
            "in_progress",
            "waiting",
            &[("waiting_for", json!(null), json!(["apollo"]))],
        );
        assert!(waiting.contains("claimed_by: agent:s1"), "{waiting}");
        let blocked = step("waiting", "blocked", &[]);
        assert!(blocked.contains("claimed_by: agent:s1"), "{blocked}");
        let back = step("blocked", "in_progress", &[]);
        assert!(back.contains("claimed_by: agent:s1"), "{back}");
        let todo = step("in_progress", "todo", &[]);
        assert!(!todo.contains("claimed_by"), "{todo}");
        for category in ["backlog", "done", "dropped"] {
            repo.write(
                "w/tasks/T1-a.md",
                "---\nariane: 3\nnode: w\nid: T1\ntitle: A\nstatus: in_progress\nclaimed_by: apollo\n---\n# A\n",
            );
            let text = step("in_progress", category, &[]);
            assert!(!text.contains("claimed_by"), "{category}: {text}");
        }
    }

    #[test]
    fn an_edit_that_does_not_change_the_status_leaves_a_stale_claim_for_doctor() {
        let repo = Repo::new();
        repo.write(
            "w/tasks/T1-a.md",
            "---\nariane: 3\nnode: w\nid: T1\ntitle: A\nstatus: todo\nclaimed_by: agent:s1\n---\n# A\n",
        );
        let path = "tree/w/tasks/T1-a.md";
        let tree = Tree::load(repo.root()).unwrap();
        apply(
            &tree,
            &patch(path, &[("priority", json!(null), json!("high"))]),
        )
        .unwrap();
        let text = std::fs::read_to_string(repo.root().join(path)).unwrap();
        assert!(text.contains("claimed_by: agent:s1"), "{text}");
    }

    #[test]
    fn the_body_is_replaced_only_from_the_text_last_read() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let path = "tree/p/tasks/T001-a.md";
        let stale = patch(path, &[("body", json!("old"), json!("# A\n\nNew\n"))]);
        assert!(matches!(apply(&tree, &stale), Err(Refusal::Conflict(_))));
        let fresh = patch(
            path,
            &[(
                "body",
                json!("# A\n\nBody  with  spaces\n"),
                json!("# A\n\nNew\n"),
            )],
        );
        apply(&tree, &fresh).unwrap();
        let text = std::fs::read_to_string(repo.root().join(path)).unwrap();
        assert!(text.ends_with("---\n# A\n\nNew\n"), "{text}");
        assert!(text.contains("mod: Forge"));
    }

    /// Builds a patch from a path and `(key, from, to)` triples.
    fn patch(path: &str, changes: &[(&str, Json, Json)]) -> Patch {
        Patch {
            path: path.to_owned(),
            changes: changes
                .iter()
                .map(|(key, from, to)| {
                    (
                        (*key).to_owned(),
                        Change {
                            from: from.clone(),
                            to: to.clone(),
                        },
                    )
                })
                .collect(),
        }
    }

    /// Reads a file of the fixture tree.
    fn read(repo: &Repo, relative: &str) -> String {
        std::fs::read_to_string(repo.root().join("tree").join(relative)).unwrap()
    }

    #[test]
    fn changes_a_status_and_inserts_new_keys_in_canonical_order_keeping_custom_keys_and_body() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        apply(
            &tree,
            &patch(
                "tree/p/tasks/T001-a.md",
                &[
                    ("status", json!("a-faire"), json!("valide")),
                    ("size", Json::Null, json!(2)),
                    ("priority", Json::Null, json!("high")),
                ],
            ),
        )
        .unwrap();
        assert_eq!(
            read(&repo, "p/tasks/T001-a.md"),
            format!(
                "---\nariane: 3\nnode: p\nid: T001\ntitle: A\nstatus: valide\nsize: 2\npriority: high\nclosed: {}\nrelease: '1.0'\nmod: Forge\n---\n# A\n\nBody  with  spaces\n",
                closed::today()
            )
        );
    }

    #[test]
    fn leaving_done_removes_closed_and_other_edits_of_a_done_item_keep_it() {
        let repo = sample();
        repo.write(
            "p/tasks/T002-b.md",
            "---\nariane: 3\nnode: p\nid: T002\ntitle: B\nstatus: valide\nclosed: 2026-01-02\n---\n# B\n",
        );
        let path = "tree/p/tasks/T002-b.md";
        let tree = Tree::load(repo.root()).unwrap();
        apply(&tree, &patch(path, &[("size", Json::Null, json!(2))])).unwrap();
        assert!(read(&repo, "p/tasks/T002-b.md").contains("closed: 2026-01-02"));
        let tree = Tree::load(repo.root()).unwrap();
        apply(
            &tree,
            &patch(path, &[("status", json!("valide"), json!("a-faire"))]),
        )
        .unwrap();
        assert!(!read(&repo, "p/tasks/T002-b.md").contains("closed"));
    }

    #[test]
    fn a_reflexion_never_gets_a_closing_date() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        apply(
            &tree,
            &patch(
                "tree/p/reflexions/R001-r.md",
                &[("status", json!("open"), json!("settled"))],
            ),
        )
        .unwrap();
        assert!(!read(&repo, "p/reflexions/R001-r.md").contains("closed"));
    }

    #[test]
    fn a_null_to_removes_the_key_and_keeps_the_order_of_the_others() {
        let repo = sample();
        repo.write(
            "p/tasks/T002-b.md",
            "---\nariane: 3\nnode: p\nid: T002\ntitle: B\nstatus: a-faire\nimpact: low\npriority: high\ncreated: 2026-01-02\nmod: X\n---\n# B\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        apply(
            &tree,
            &patch(
                "tree/p/tasks/T002-b.md",
                &[("impact", json!("low"), Json::Null)],
            ),
        )
        .unwrap();
        assert_eq!(
            read(&repo, "p/tasks/T002-b.md"),
            "---\nariane: 3\nnode: p\nid: T002\ntitle: B\nstatus: a-faire\npriority: high\ncreated: 2026-01-02\nmod: X\n---\n# B\n"
        );
    }

    #[test]
    fn a_size_is_written_as_an_integer_and_read_back_as_the_size_it_stands_for() {
        let repo = sample();
        repo.write(
            "p/tasks/T003-c.md",
            "---\nariane: 2\nnode: p\nid: T003\ntitle: C\nstatus: a-faire\nsize: M\n---\n# C\n",
        );
        let path = "tree/p/tasks/T003-c.md";
        let tree = Tree::load(repo.root()).unwrap();
        for refused in [json!("5"), json!(4), json!(-1), json!(1.5)] {
            let refusal = apply(&tree, &patch(path, &[("size", json!(3), refused)])).unwrap_err();
            assert!(matches!(refusal, Refusal::Invalid(_)), "{refusal:?}");
        }
        apply(&tree, &patch(path, &[("size", json!(3), json!(13))])).unwrap();
        assert!(read(&repo, "p/tasks/T003-c.md").contains("\nsize: 13\n"));
    }

    #[test]
    fn a_stale_from_is_a_conflict_and_writes_nothing() {
        let repo = sample();
        let before = read(&repo, "p/tasks/T001-a.md");
        let tree = Tree::load(repo.root()).unwrap();
        let refusal = apply(
            &tree,
            &patch(
                "tree/p/tasks/T001-a.md",
                &[
                    ("status", json!("valide"), json!("a-faire")),
                    ("size", Json::Null, json!(2)),
                ],
            ),
        )
        .unwrap_err();
        assert_eq!(
            refusal,
            Refusal::Conflict(BTreeMap::from([
                ("size".to_owned(), Json::Null),
                ("status".to_owned(), json!("a-faire")),
            ]))
        );
        assert_eq!(read(&repo, "p/tasks/T001-a.md"), before);
    }

    #[test]
    fn values_outside_the_vocabulary_or_the_workflow_are_invalid() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let invalid = |path: &str, key: &str, from: Json, to: Json| {
            matches!(
                apply(&tree, &patch(path, &[(key, from, to)])),
                Err(Refusal::Invalid(_))
            )
        };
        assert!(invalid(
            "tree/p/tasks/T001-a.md",
            "size",
            Json::Null,
            json!("XXL")
        ));
        assert!(invalid(
            "tree/p/tasks/T001-a.md",
            "status",
            json!("a-faire"),
            json!("todo")
        ));
        assert!(invalid(
            "tree/p/tasks/T001-a.md",
            "status",
            json!("a-faire"),
            Json::Null
        ));
        assert!(invalid(
            "tree/p/reflexions/R001-r.md",
            "status",
            json!("open"),
            json!("valide")
        ));
        assert!(invalid(
            "tree/p/ressources/D001-d.md",
            "status",
            Json::Null,
            json!("a-faire")
        ));
        assert!(!invalid(
            "tree/p/reflexions/R001-r.md",
            "status",
            json!("open"),
            json!("trial")
        ));
    }

    #[test]
    fn a_path_that_is_not_an_item_or_a_key_that_is_not_editable_is_a_bad_request() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let bad = |path: &str, key: &str| {
            matches!(
                apply(&tree, &patch(path, &[(key, Json::Null, json!("x"))])),
                Err(Refusal::BadRequest(_))
            )
        };
        assert!(bad("tree/../Cargo.toml", "size"));
        assert!(bad("/etc/passwd", "size"));
        assert!(bad("tree/p/README.md", "size"));
        assert!(bad("tree/p/tasks/T001-a.md", "title"));
    }

    fn ranked() -> Repo {
        let repo = sample();
        repo.write(
            "p/tasks/T002-b.md",
            "---\nariane: 3\nnode: p\nid: T002\ntitle: B\nstatus: a-faire\nrank: 1000\n---\n# B\n",
        )
        .write(
            "p/tasks/T003-c.md",
            "---\nariane: 3\nnode: p\nid: T003\ntitle: C\nstatus: a-faire\nrank: 2000\n---\n# C\n",
        );
        repo
    }

    fn request(
        path: &str,
        place: Place,
        other: Option<&str>,
        seen: &[(&str, Option<i64>)],
    ) -> Move {
        Move {
            path: path.to_owned(),
            place,
            other: other.map(str::to_owned),
            seen: seen
                .iter()
                .map(|(path, rank)| ((*path).to_owned(), *rank))
                .collect(),
            status: None,
        }
    }

    fn rank_in(repo: &Repo, path: &str) -> Option<i64> {
        let text = std::fs::read_to_string(repo.root().join(path)).unwrap();
        Document::parse(&text).integer("rank")
    }

    const A: &str = "tree/p/tasks/T001-a.md";
    const B: &str = "tree/p/tasks/T002-b.md";
    const C: &str = "tree/p/tasks/T003-c.md";

    #[test]
    fn a_move_writes_the_rank_of_the_moved_item_only() {
        let repo = ranked();
        let tree = Tree::load(repo.root()).unwrap();
        let moved = request(
            C,
            Place::Before,
            Some(B),
            &[(C, Some(2000)), (B, Some(1000))],
        );
        let written = rank(&tree, &moved).unwrap();
        assert_eq!(written, [repo.root().join(C)]);
        assert_eq!(rank_in(&repo, C), Some(0));
    }

    #[test]
    fn a_rank_changed_since_it_was_seen_refuses_the_move() {
        let repo = ranked();
        let tree = Tree::load(repo.root()).unwrap();
        let stale = request(C, Place::Top, None, &[(C, Some(1500))]);
        let Err(Refusal::Conflict(current)) = rank(&tree, &stale) else {
            panic!("a stale rank must conflict");
        };
        assert_eq!(current[C], json!(2000));
        assert_eq!(rank_in(&repo, C), Some(2000));
    }

    #[test]
    fn a_drop_into_another_column_changes_the_status_and_the_place() {
        let repo = ranked();
        let tree = Tree::load(repo.root()).unwrap();
        let mut moved = request(
            A,
            Place::After,
            Some(B),
            &[(A, None), (B, Some(1000)), (C, Some(2000))],
        );
        moved.status = Some(Change {
            from: json!("a-faire"),
            to: json!("valide"),
        });
        rank(&tree, &moved).unwrap();
        let text = std::fs::read_to_string(repo.root().join(A)).unwrap();
        assert!(text.contains("status: valide"), "{text}");
        assert!(
            text.contains(&format!("closed: {}", closed::today())),
            "{text}"
        );
        assert_eq!(rank_in(&repo, A), Some(1500));
    }

    #[test]
    fn a_drop_into_a_column_where_a_claim_ends_removes_the_holder() {
        let repo = ranked();
        repo.write(
            "p/tasks/T001-a.md",
            "---\nariane: 3\nnode: p\nid: T001\ntitle: A\nstatus: a-faire\nclaimed_by: agent:s1\n---\n# A\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        let mut moved = request(A, Place::Bottom, None, &[(A, None)]);
        moved.status = Some(Change {
            from: json!("a-faire"),
            to: json!("valide"),
        });
        rank(&tree, &moved).unwrap();
        let text = std::fs::read_to_string(repo.root().join(A)).unwrap();
        assert!(text.contains("status: valide"), "{text}");
        assert!(!text.contains("claimed_by"), "{text}");
    }

    #[test]
    fn a_refused_move_writes_nothing_not_even_its_status() {
        let repo = ranked();
        let tree = Tree::load(repo.root()).unwrap();
        let mut across = request(A, Place::Before, Some("tree/p/reflexions/R001-r.md"), &[]);
        across.status = Some(Change {
            from: json!("a-faire"),
            to: json!("valide"),
        });
        assert!(matches!(rank(&tree, &across), Err(Refusal::Invalid(_))));
        let text = std::fs::read_to_string(repo.root().join(A)).unwrap();
        assert!(text.contains("status: a-faire"), "{text}");
        let without_other = request(A, Place::Before, None, &[]);
        assert!(matches!(
            rank(&tree, &without_other),
            Err(Refusal::BadRequest(_))
        ));
    }
}
