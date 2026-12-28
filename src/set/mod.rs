//! Changing the keys of an item's header through the CLI (SPEC.md §1.3
//! *Changing a key*): `<key>=<value>`, `<key>+=<value>` and `<key>-=<value>`
//! pairs ([`Assignment`]) read by the type the schema gives the key
//! ([`apply`]), the keys that dedicated commands own refused with the command
//! to run instead ([`owner`]), and which `doctor` findings keep a header from
//! being written ([`blocks`]). `ariane set` ([`command::run`]) and
//! `ariane new --set` share them.

pub mod command;

use std::collections::BTreeMap;
use std::process::ExitCode;

use anyhow::Result;
use serde_json::json;
use yaml_serde::{Mapping, Value};

use crate::doctor::{Check, Finding, Severity};
use crate::item;
use crate::node::{FieldDecl, FieldType};
use crate::relations::Index;
use crate::schema::{self, ValueType};
use crate::tree::NodePath;

/// How a pair changes its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// `<key>=<value>`: the value replaces the key's, an empty one removes the key.
    Replace,
    /// `<key>+=<value>`: the entry is added to the key's list, once.
    Add,
    /// `<key>-=<value>`: the entry is taken out of the key's list.
    Remove,
}

/// One change asked of a header: a key, how it changes and the value given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    /// The key, as written in the header.
    pub key: String,
    /// Replace, add to or remove from the key.
    pub operation: Operation,
    /// The value, trimmed; empty to remove the key with [`Operation::Replace`].
    pub value: String,
}

impl Assignment {
    /// Reads `<key>=<value>`, `<key>+=<value>` or `<key>-=<value>`, split at
    /// the first `=`.
    ///
    /// # Errors
    ///
    /// The reason, when `raw` has no `=` or names no key.
    pub fn parse(raw: &str) -> Result<Assignment, String> {
        let Some((left, value)) = raw.split_once('=') else {
            return Err(format!(
                "`{raw}` is not `<key>=<value>`, `<key>+=<value>` or `<key>-=<value>`"
            ));
        };
        let (key, operation) = if let Some(key) = left.strip_suffix('+') {
            (key, Operation::Add)
        } else if let Some(key) = left.strip_suffix('-') {
            (key, Operation::Remove)
        } else {
            (left, Operation::Replace)
        };
        let key = key.trim();
        if key.is_empty() || key.chars().any(char::is_whitespace) {
            return Err(format!("`{raw}` names no key"));
        }
        Ok(Assignment {
            key: key.to_owned(),
            operation,
            value: value.trim().to_owned(),
        })
    }
}

/// Which command asks for the change, for the command a refusal points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caller {
    /// `ariane set` on an existing item.
    Set,
    /// `ariane new --set` on the item it creates.
    New,
}

/// Why `key` is not changed by a pair, naming what writes it instead, when a
/// dedicated command or an argument of `ariane new` owns it; `None` for a key
/// a pair may change. `reference` names the item in the commands given.
pub fn owner(key: &str, reference: &str, caller: Caller) -> Option<String> {
    let reason = match (key, caller) {
        ("status", Caller::Set) => {
            format!("`status` changes with `ariane status {reference} <status>`")
        }
        ("status", Caller::New) => "`status` is given with `--status`".to_owned(),
        ("release", Caller::Set) => format!(
            "`release` changes with `ariane release assign {reference} <name>`, `--none` to remove it"
        ),
        ("release", Caller::New) => "`release` is given with `--release`".to_owned(),
        ("title", Caller::New) => "the title is the third argument of `ariane new`".to_owned(),
        ("claimed_by", _) => format!(
            "`claimed_by` is written by `ariane claim {reference}` and `ariane unclaim {reference}`"
        ),
        ("waiting_for" | "waiting_on" | "waiting_since", _) => format!(
            "`{key}` is written by `ariane status {reference} <waiting status> --for <handle> --on <reason>`"
        ),
        ("closed", _) => {
            "`closed` is written by `ariane status`, with the status it dates".to_owned()
        }
        ("history", _) => {
            "`history` is written by the commands that change a status or a holder".to_owned()
        }
        ("answer" | "answered", _) => format!("`{key}` is written by `ariane answer`"),
        ("options", _) => {
            "`options` is written by `ariane ask --option` and `ariane answer --other`".to_owned()
        }
        ("rank", _) => format!(
            "`rank` changes with `ariane rank {reference}` and `--before`, `--after`, `--top` or `--bottom`"
        ),
        ("ariane", _) => "`ariane` is the schema version, written by `ariane migrate`".to_owned(),
        ("id" | "node" | "created", _) => {
            format!("`{key}` is set when the item is created and never changes")
        }
        _ => return None,
    };
    Some(reason)
}

/// Where the pairs are applied: the item's node, the custom keys its node
/// declares, and every item of the tree, to resolve references.
pub struct Target<'a> {
    /// The node holding the item.
    pub node: &'a NodePath,
    /// The `[fields]` declarations applying to the node.
    pub fields: &'a BTreeMap<String, FieldDecl>,
    /// The items of the tree, by node and id.
    pub index: &'a Index<'a>,
}

/// The shape a key's value is read into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// A whole number, negative ones included.
    Integer,
    /// A size out of [`schema::SIZES`].
    Size,
    /// Any number.
    Number,
    /// `true` or `false`.
    Boolean,
    /// A string.
    Text,
    /// One item reference.
    Reference,
    /// A list of strings.
    List,
    /// A list of item references.
    References,
}

impl Shape {
    /// Whether the value is a list, which `+=` and `-=` change entry by entry.
    fn is_list(self) -> bool {
        matches!(self, Shape::List | Shape::References)
    }

    /// Whether its strings name items, written as `ariane new` writes them.
    fn holds_references(self) -> bool {
        matches!(self, Shape::Reference | Shape::References)
    }
}

/// The shape of `key`: its type in [`schema::CORE_KEYS`] for a core key, its
/// `[fields]` declaration for a declared custom key; for another key, a list
/// when it is one already or the pair adds or removes an entry, a string
/// otherwise.
fn shape(key: &str, target: &Target, existing: Option<&Value>, operation: Operation) -> Shape {
    if let Some(core) = schema::core_key(key) {
        return match core.value {
            ValueType::Version | ValueType::Integer => Shape::Integer,
            ValueType::Size => Shape::Size,
            ValueType::Reference => Shape::Reference,
            ValueType::References => Shape::References,
            ValueType::Texts
            | ValueType::External
            | ValueType::Branches
            | ValueType::PullRequests
            | ValueType::People
            | ValueType::Roles
            | ValueType::Touches
            | ValueType::History
            | ValueType::Personas
            | ValueType::Options => Shape::List,
            ValueType::Text
            | ValueType::Node
            | ValueType::Name
            | ValueType::Id
            | ValueType::Status
            | ValueType::Date
            | ValueType::Claimant
            | ValueType::Enum(_) => Shape::Text,
        };
    }
    if let Some(declaration) = target.fields.get(key) {
        return match declaration.kind {
            FieldType::String | FieldType::Date | FieldType::Enum => Shape::Text,
            FieldType::Integer => Shape::Integer,
            FieldType::Number => Shape::Number,
            FieldType::Boolean => Shape::Boolean,
            FieldType::Ref => Shape::Reference,
            FieldType::ListOfStrings => Shape::List,
            FieldType::ListOfRefs => Shape::References,
        };
    }
    if operation != Operation::Replace || existing.is_some_and(Value::is_sequence) {
        Shape::List
    } else {
        Shape::Text
    }
}

/// Applies `assignment` to `header`, the key kept at its place or a new one
/// inserted at its place in the canonical order ([`item::set_key`]). A list
/// left empty loses its key; adding an entry already there changes nothing,
/// and removing one that is not changes nothing and gives back the warning
/// to print. A key a dedicated command owns is the caller's to refuse first
/// ([`owner`]).
///
/// # Errors
///
/// The reason, when the value does not read as the key's type, or `+=` or
/// `-=` names a key that is not a list.
pub fn apply(
    header: &mut Mapping,
    assignment: &Assignment,
    target: &Target,
) -> Result<Option<String>, String> {
    let key = assignment.key.as_str();
    let value = assignment.value.as_str();
    let shape = shape(key, target, header.get(key), assignment.operation);
    if assignment.operation != Operation::Replace && !shape.is_list() {
        return Err(format!("`{key}` is not a list: write `{key}=<value>`"));
    }
    if value.is_empty() {
        return match assignment.operation {
            Operation::Replace => {
                item::set_key(header, key, None);
                Ok(None)
            }
            Operation::Add | Operation::Remove => Err(format!("`{key}` takes no empty entry")),
        };
    }
    let wanted = match assignment.operation {
        Operation::Replace if shape.is_list() => {
            Value::Sequence(vec![Value::String(written(value, shape, target))])
        }
        Operation::Replace => scalar(key, value, shape, target)?,
        Operation::Add => {
            let mut entries = entries(header.get(key));
            let entry = written(value, shape, target);
            if !entries
                .iter()
                .any(|existing| same(existing, &entry, shape, target))
            {
                entries.push(Value::String(entry));
            }
            Value::Sequence(entries)
        }
        Operation::Remove => {
            let mut entries = entries(header.get(key));
            let count = entries.len();
            entries.retain(|existing| !same(existing, value, shape, target));
            if entries.len() == count {
                return Ok(Some(format!(
                    "`{value}` is not in `{key}`, nothing removed"
                )));
            }
            if entries.is_empty() {
                item::set_key(header, key, None);
                return Ok(None);
            }
            Value::Sequence(entries)
        }
    };
    item::set_key(header, key, Some(wanted));
    Ok(None)
}

/// The value of a key that is not a list, read as its shape.
///
/// # Errors
///
/// The reason, when `value` does not read as an integer, a size, a number or
/// a boolean where the key takes one.
fn scalar(key: &str, value: &str, shape: Shape, target: &Target) -> Result<Value, String> {
    match shape {
        Shape::Integer => value
            .parse::<i64>()
            .map(Value::from)
            .map_err(|_| format!("`{key}` takes an integer, not `{value}`")),
        Shape::Size => value
            .parse::<u64>()
            .ok()
            .filter(|size| schema::SIZES.contains(size))
            .map(Value::from)
            .ok_or_else(|| format!("`{key}` takes 1, 2, 3, 5, 8 or 13, not `{value}`")),
        Shape::Number => value
            .parse::<i64>()
            .map(Value::from)
            .or_else(|_| value.parse::<f64>().map(Value::from))
            .map_err(|_| format!("`{key}` takes a number, not `{value}`")),
        Shape::Boolean => match value {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            _ => Err(format!("`{key}` takes `true` or `false`, not `{value}`")),
        },
        Shape::Text | Shape::Reference | Shape::List | Shape::References => {
            Ok(Value::String(written(value, shape, target)))
        }
    }
}

/// `value` as the header writes it: a reference to an existing item in the
/// form `ariane new` writes (its bare id within the node, `<node>#<id>`
/// across nodes), any other value as given.
fn written(value: &str, shape: Shape, target: &Target) -> String {
    if shape.holds_references()
        && let Some(found) = target.index.resolve(value, target.node)
        && let Some(reference) = crate::create::short_reference(found, target.node)
    {
        return reference;
    }
    value.to_owned()
}

/// The entries of a list key: its entries, a lone value as one entry, none
/// when the key is absent.
fn entries(existing: Option<&Value>) -> Vec<Value> {
    match existing {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Sequence(entries)) => entries.clone(),
        Some(other) => vec![other.clone()],
    }
}

/// Whether the entry `existing` is `value`: the same string, or for a list of
/// references, the same item.
fn same(existing: &Value, value: &str, shape: Shape, target: &Target) -> bool {
    let Some(existing) = existing.as_str() else {
        return false;
    };
    if existing == value {
        return true;
    }
    shape.holds_references()
        && match (
            target.index.resolve(existing, target.node),
            target.index.resolve(value, target.node),
        ) {
            (Some(one), Some(other)) => one.file == other.file,
            _ => false,
        }
}

/// Whether a `doctor` finding keeps a header from being written: every error,
/// and a warning that what is written is not read, a kind or a key whose
/// feature is off in the node.
pub fn blocks(finding: &Finding) -> bool {
    finding.severity == Severity::Error
        || matches!(
            finding.check,
            Check::FeatureOff | Check::RolesOff | Check::PersonasOff
        )
}

/// The findings of `after` that `before` did not have, split into those that
/// keep the item from being written ([`blocks`]) and the warnings to print.
pub fn fresh<'a>(before: &[Finding], after: &'a [Finding]) -> (Vec<&'a Finding>, Vec<&'a Finding>) {
    after
        .iter()
        .filter(|finding| {
            !before
                .iter()
                .any(|old| old.check == finding.check && old.message == finding.message)
        })
        .partition(|finding| blocks(finding))
}

/// Says why nothing was written, on stderr and, with `--json`, as
/// `{"refused": <reason>}`; exits `1`.
///
/// # Errors
///
/// Fails only if the JSON cannot be written.
pub fn refused(reason: &str, json: bool) -> Result<ExitCode> {
    eprintln!("ariane: refused: {reason}");
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "refused": reason }))?
        );
    }
    Ok(ExitCode::from(1))
}

/// Unit tests of reading pairs and applying them by the key's type.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::Tree;
    use crate::tree::fixture::Repo;

    fn header(yaml: &str) -> Mapping {
        yaml_serde::from_str(yaml).unwrap()
    }

    fn applied(repo: &Repo, yaml: &str, pairs: &[&str]) -> Result<Mapping, String> {
        let tree = Tree::load(repo.root()).unwrap();
        let node = NodePath::new("p");
        let index = Index::new(&tree);
        let effective = tree.configs.effective(&node);
        let target = Target {
            node: &node,
            fields: &effective.fields,
            index: &index,
        };
        let mut mapping = header(yaml);
        for pair in pairs {
            apply(&mut mapping, &Assignment::parse(pair)?, &target)?;
        }
        Ok(mapping)
    }

    fn sample() -> Repo {
        let repo = Repo::new();
        repo.write(
            "p/node.toml",
            "[fields.points]\ntype = \"number\"\n\n[fields.urgent]\ntype = \"boolean\"\n\n[fields.blocks]\ntype = \"list<ref>\"\n",
        )
        .write("p/tasks/T1-a.md", "---\nid: T1\n---\n")
        .write("p/tasks/T2-b.md", "---\nid: T2\n---\n")
        .write("q/tasks/T1-c.md", "---\nid: T1\n---\n");
        repo
    }

    #[test]
    fn a_pair_reads_its_operation_from_the_sign_before_the_first_equals() {
        let parsed = Assignment::parse("refs+=a=b").unwrap();
        assert_eq!(parsed.key, "refs");
        assert_eq!(parsed.operation, Operation::Add);
        assert_eq!(parsed.value, "a=b");
        assert_eq!(
            Assignment::parse("depends_on-=T1").unwrap().operation,
            Operation::Remove
        );
        assert_eq!(Assignment::parse("size=").unwrap().value, "");
        assert!(Assignment::parse("size").is_err());
        assert!(Assignment::parse("=5").is_err());
        assert!(Assignment::parse("+=5").is_err());
    }

    #[test]
    fn each_value_takes_the_type_of_its_key() {
        let repo = sample();
        let mapping = applied(
            &repo,
            "id: T9\n",
            &[
                "size=5",
                "rank=-3",
                "points=2.5",
                "urgent=true",
                "target=2027-01-15",
                "external=monday:42",
                "parent=q#T1",
                "custom=free",
            ],
        )
        .unwrap();
        assert_eq!(mapping.get("size"), Some(&Value::from(5_u64)));
        assert_eq!(mapping.get("rank"), Some(&Value::from(-3_i64)));
        assert_eq!(mapping.get("points"), Some(&Value::from(2.5_f64)));
        assert_eq!(mapping.get("urgent"), Some(&Value::Bool(true)));
        assert_eq!(
            mapping.get("target").and_then(Value::as_str),
            Some("2027-01-15")
        );
        assert_eq!(
            mapping.get("external"),
            Some(&Value::Sequence(vec![Value::from("monday:42")]))
        );
        assert_eq!(mapping.get("parent").and_then(Value::as_str), Some("q#T1"));
        assert_eq!(mapping.get("custom").and_then(Value::as_str), Some("free"));
    }

    #[test]
    fn a_value_that_does_not_read_as_its_type_is_refused() {
        let repo = sample();
        for pair in ["size=4", "size=big", "rank=first", "points=x", "urgent=yes"] {
            assert!(applied(&repo, "id: T9\n", &[pair]).is_err(), "{pair}");
        }
        assert!(applied(&repo, "id: T9\n", &["size+=5"]).is_err());
        assert!(applied(&repo, "id: T9\n", &["refs+="]).is_err());
    }

    #[test]
    fn list_entries_are_added_once_and_removed_by_the_item_they_name() {
        let repo = sample();
        let mapping = applied(
            &repo,
            "id: T9\ndepends_on:\n- T1\n",
            &[
                "depends_on+=p#T2",
                "depends_on+=T2",
                "depends_on-=p#T1",
                "blocks+=p#T1",
                "notes+=one",
            ],
        )
        .unwrap();
        assert_eq!(
            mapping.get("depends_on"),
            Some(&Value::Sequence(vec![Value::from("T2")]))
        );
        assert_eq!(
            mapping.get("blocks"),
            Some(&Value::Sequence(vec![Value::from("T1")]))
        );
        assert_eq!(
            mapping.get("notes"),
            Some(&Value::Sequence(vec![Value::from("one")]))
        );
    }

    #[test]
    fn an_empty_value_or_the_last_entry_removed_takes_the_key_out() {
        let repo = sample();
        let mapping = applied(
            &repo,
            "id: T9\nsize: 3\nrefs:\n- a\nexternal:\n- monday:1\n",
            &["size=", "refs-=a", "external-=monday:2"],
        )
        .unwrap();
        assert!(mapping.get("size").is_none());
        assert!(mapping.get("refs").is_none());
        assert_eq!(
            mapping.get("external"),
            Some(&Value::Sequence(vec![Value::from("monday:1")]))
        );
    }

    #[test]
    fn removing_an_entry_that_is_not_there_warns_and_changes_nothing() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let node = NodePath::new("p");
        let index = Index::new(&tree);
        let effective = tree.configs.effective(&node);
        let target = Target {
            node: &node,
            fields: &effective.fields,
            index: &index,
        };
        let mut mapping = header("id: T9\nrefs:\n- a\n");
        let before = mapping.clone();
        let warning = apply(
            &mut mapping,
            &Assignment::parse("refs-=docs/old.md").unwrap(),
            &target,
        )
        .unwrap();
        assert_eq!(
            warning.as_deref(),
            Some("`docs/old.md` is not in `refs`, nothing removed")
        );
        assert_eq!(mapping, before);
        let warning = apply(
            &mut mapping,
            &Assignment::parse("refs-=a").unwrap(),
            &target,
        )
        .unwrap();
        assert_eq!(warning, None);
        assert!(mapping.get("refs").is_none());
    }

    #[test]
    fn a_new_key_lands_at_its_canonical_place() {
        let repo = sample();
        let mapping = applied(
            &repo,
            "id: T9\ntitle: A\nstatus: todo\ncreated: 2026-01-01\ncustom: x\n",
            &["size=2", "type=bug"],
        )
        .unwrap();
        let keys: Vec<&str> = mapping.keys().filter_map(Value::as_str).collect();
        assert_eq!(
            keys,
            ["id", "title", "status", "type", "size", "created", "custom"]
        );
    }

    #[test]
    fn keys_of_dedicated_commands_name_the_command() {
        for key in [
            "status",
            "release",
            "claimed_by",
            "waiting_for",
            "waiting_on",
            "waiting_since",
            "closed",
            "history",
            "answer",
            "answered",
            "options",
            "ariane",
            "id",
            "node",
            "created",
            "rank",
        ] {
            assert!(owner(key, "p#T1", Caller::Set).is_some(), "{key}");
        }
        assert!(
            owner("rank", "p#T1", Caller::Set)
                .unwrap()
                .contains("ariane rank p#T1")
        );
        assert!(
            owner("status", "p#T1", Caller::Set)
                .unwrap()
                .contains("ariane status p#T1")
        );
        assert!(
            owner("release", "p#T1", Caller::Set)
                .unwrap()
                .contains("ariane release assign p#T1")
        );
        assert!(
            owner("status", "p#T1", Caller::New)
                .unwrap()
                .contains("--status")
        );
        assert!(owner("title", "p#T1", Caller::New).is_some());
        for key in ["title", "size", "depends_on", "refs", "touches", "roles"] {
            assert!(owner(key, "p#T1", Caller::Set).is_none(), "{key}");
        }
    }
}
