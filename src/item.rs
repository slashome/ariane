//! Reading and writing one item file.
//!
//! An item is a Markdown file that starts with a YAML front-matter between two
//! `---` lines (SPEC.md §1.2). This module splits a file into that header and its
//! body, parses the header into an ordered YAML mapping, and renders it back.
//!
//! The mapping keeps every key in its original order, including keys this tool
//! does not know: SPEC.md §1.3 requires a tool to write back what it did not
//! understand unchanged.

use anyhow::Result;
use serde::Serialize;
use yaml_serde::{Mapping, Value};

/// Schema version this binary implements: the value of the `ariane` key it writes and expects.
pub const SCHEMA_VERSION: u64 = 3;

/// The former item directory of backlog items, whose items are now tasks
/// (SPEC.md §1.1): `doctor` reports them and `ariane fix` moves them into `tasks/`.
pub const LEGACY_BACKLOG: &str = "backlog";

/// The nature of an item, given by the directory it sits in, never by its header
/// (SPEC.md §1.1).
///
/// `clap::ValueEnum` lets `ariane tasks --kind` accept the same words the JSON
/// uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// An item in `tasks/`, or in the former `backlog/` directory (SPEC.md §1.1).
    Task,
    /// An item in `epics/`: a large piece of work that groups stories.
    Epic,
    /// An item in `stories/`.
    Story,
    /// An item in `questions/`: a decision put to someone, never work
    /// (SPEC.md §1.1, ADR-0031).
    Question,
    /// An item in `reflexions/`.
    Reflexion,
    /// An item in `ressources/`: an external reference, never a status.
    Ressource,
    /// An archived item stored directly in `archives/`, whose kind cannot be told.
    Unknown,
}

impl Kind {
    /// Maps an item directory name to its kind, or `None` for any other directory.
    ///
    /// `backlog/` is a former item directory: its items are tasks waiting in a
    /// status of the `backlog` category, read as tasks until `ariane fix` moves
    /// them into `tasks/` ([`LEGACY_BACKLOG`]).
    pub fn from_dir(name: &str) -> Option<Kind> {
        match name {
            "tasks" | LEGACY_BACKLOG => Some(Kind::Task),
            "epics" => Some(Kind::Epic),
            "stories" => Some(Kind::Story),
            "questions" => Some(Kind::Question),
            "reflexions" => Some(Kind::Reflexion),
            "ressources" => Some(Kind::Ressource),
            _ => None,
        }
    }

    /// The item directory a kind sits in, the inverse of [`Kind::from_dir`];
    /// `None` for [`Kind::Unknown`], which names no directory of its own.
    pub fn dir_name(self) -> Option<&'static str> {
        match self {
            Kind::Task => Some("tasks"),
            Kind::Epic => Some("epics"),
            Kind::Story => Some("stories"),
            Kind::Question => Some("questions"),
            Kind::Reflexion => Some("reflexions"),
            Kind::Ressource => Some("ressources"),
            Kind::Unknown => None,
        }
    }
}

/// What was found at the top of an item file.
#[derive(Debug, Clone, PartialEq)]
pub enum Header {
    /// No front-matter: the file does not start with a closed `---` block.
    Missing,
    /// A front-matter that is not a YAML mapping; carries the parser's message.
    Malformed(String),
    /// A parsed front-matter, keys in file order.
    Present(Mapping),
}

/// An item file split into its header and its Markdown body.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    /// The front-matter, if any.
    pub header: Header,
    /// Everything after the closing `---`, untouched.
    pub body: String,
}

impl Document {
    /// Splits `text` into a header and a body and parses the header.
    ///
    /// Never fails: a file without front-matter or with invalid YAML is still a
    /// document, and the problem is recorded in [`Header`] for `doctor` to report.
    pub fn parse(text: &str) -> Document {
        let Some((yaml, body)) = split(text) else {
            return Document {
                header: Header::Missing,
                body: text.to_owned(),
            };
        };
        let header = match yaml_serde::from_str::<Value>(yaml) {
            Ok(Value::Mapping(mapping)) => Header::Present(mapping),
            Ok(Value::Null) => Header::Present(Mapping::new()),
            Ok(_) => Header::Malformed("the front-matter is not a mapping".to_owned()),
            Err(error) => Header::Malformed(error.to_string()),
        };
        Document {
            header,
            body: body.to_owned(),
        }
    }

    /// The header mapping when the front-matter was parsed, `None` otherwise.
    pub fn mapping(&self) -> Option<&Mapping> {
        match &self.header {
            Header::Present(mapping) => Some(mapping),
            _ => None,
        }
    }

    /// The schema version written in the `ariane` key, if it is an integer.
    ///
    /// The `?` operator inside a function returning `Option` returns `None` as soon
    /// as one step is missing: no header, no key, or a value that is not an integer.
    pub fn version(&self) -> Option<u64> {
        self.mapping()?.get("ariane")?.as_u64()
    }

    /// The value of `key` when it is an integer, such as `rank`.
    pub fn integer(&self, key: &str) -> Option<i64> {
        self.mapping()?.get(key)?.as_i64()
    }

    /// The value of `key` when it is a string.
    ///
    /// The returned `&str` borrows from the document, so it lives as long as the
    /// document does and nothing is copied.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.mapping()?.get(key)?.as_str()
    }

    /// The item's `size`, read tolerantly by [`crate::schema::read_size`]: an
    /// integer such as `5`, or a size of schema version 2 such as `M`.
    pub fn size(&self) -> Option<u64> {
        crate::schema::read_size(self.mapping()?.get("size")?)
    }

    /// The string entries of `key` when it is a list, such as `external`; empty
    /// when the key is missing or not a list, and entries that are not strings
    /// are skipped.
    pub fn texts(&self, key: &str) -> Vec<&str> {
        self.mapping()
            .and_then(|mapping| mapping.get(key))
            .and_then(Value::as_sequence)
            .map(|entries| entries.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default()
    }
}

/// Builds the text of an item file from a header mapping and a body.
///
/// # Errors
///
/// Fails if the mapping cannot be serialized to YAML.
pub fn render(header: &Mapping, body: &str) -> Result<String> {
    let yaml = yaml_serde::to_string(header)?;
    Ok(format!("---\n{yaml}---\n{body}"))
}

/// Writes `wanted` under `key`, or removes the key when `wanted` is `None`.
///
/// An existing key keeps its place. A new key is inserted right after the last
/// core key that precedes it in the canonical order, so custom keys stay where
/// they were. `Mapping` keeps insertion order, so the insertion rebuilds it.
pub fn set_key(header: &mut Mapping, key: &str, wanted: Option<Value>) {
    let Some(value) = wanted else {
        header.shift_remove(key);
        return;
    };
    if let Some(slot) = header.get_mut(key) {
        *slot = value;
        return;
    }
    let rank = |name: &str| {
        crate::schema::CORE_KEYS
            .iter()
            .position(|core| core.name == name)
    };
    let Some(own) = rank(key) else {
        header.insert(Value::String(key.to_owned()), value);
        return;
    };
    let anchor = header
        .iter()
        .enumerate()
        .filter(|(_, (name, _))| {
            name.as_str()
                .and_then(rank)
                .is_some_and(|position| position < own)
        })
        .map(|(index, _)| index)
        .last();
    let insert_at = anchor.map_or(0, |index| index + 1);
    let mut rebuilt = Mapping::new();
    let mut pending = Some(value);
    for (index, (name, existing)) in std::mem::take(header).into_iter().enumerate() {
        if index == insert_at
            && let Some(value) = pending.take()
        {
            rebuilt.insert(Value::String(key.to_owned()), value);
        }
        rebuilt.insert(name, existing);
    }
    if let Some(value) = pending {
        rebuilt.insert(Value::String(key.to_owned()), value);
    }
    *header = rebuilt;
}

/// Rewrites the top-level scalar `key` of a file's front-matter as one line,
/// leaving every other byte of the file as it was, or removes it when `value`
/// is `None`.
///
/// A new key is inserted after the last core key that precedes it in the
/// canonical order (SPEC §1.3), after that key's indented lines if it holds a
/// list. Returns `None` when the file has no front-matter opened and closed by
/// a plain `---\n` line; the caller then rewrites the whole header.
pub fn set_scalar_line(text: &str, key: &str, value: Option<&str>) -> Option<String> {
    let rest = text.strip_prefix("---\n")?;
    let close = rest
        .find("\n---\n")
        .map(|index| index + 1)
        .or_else(|| rest.starts_with("---\n").then_some(0))?;
    let (front, tail) = rest.split_at(close);
    let lines: Vec<&str> = front.split_inclusive('\n').collect();
    let written = value.map(|value| format!("{key}: {value}\n"));
    let mut output: Vec<String> = lines.iter().map(|line| (*line).to_owned()).collect();
    if let Some(index) = lines.iter().position(|line| key_of(line) == Some(key)) {
        match written {
            Some(line) => output[index] = line,
            None => {
                output.remove(index);
            }
        }
    } else if let Some(line) = written {
        let own = crate::schema::CORE_KEYS
            .iter()
            .position(|core| core.name == key);
        let before = |name: &str| {
            let position = crate::schema::CORE_KEYS
                .iter()
                .position(|core| core.name == name);
            matches!((position, own), (Some(position), Some(own)) if position < own)
        };
        let last = lines
            .iter()
            .rposition(|line| key_of(line).is_some_and(before));
        let at = last.map_or(0, |last| {
            (last + 1..lines.len())
                .find(|&index| key_of(lines[index]).is_some())
                .unwrap_or(lines.len())
        });
        output.insert(at, line);
    }
    Some(format!("---\n{}{tail}", output.concat()))
}

/// The key a front-matter line opens at the top level, `None` for an indented,
/// list or comment line.
fn key_of(line: &str) -> Option<&str> {
    let first = line.chars().next()?;
    if first.is_whitespace() || first == '-' || first == '#' {
        return None;
    }
    line.split_once(':').map(|(name, _)| name.trim())
}

/// Cuts a file into its front-matter text and its body, without parsing either.
///
/// The front-matter must open on the very first line (after an optional byte
/// order mark) and close on a line made only of `---`. Both returned slices
/// borrow from `text`. Returns `None` when there is no closed front-matter.
fn split(text: &str) -> Option<(&str, &str)> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let rest = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))?;
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']) == "---" {
            return Some((&rest[..offset], &rest[offset + line.len()..]));
        }
        offset += line.len();
    }
    None
}

/// Unit tests of front-matter splitting, parsing and rendering.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_lives_in_questions_with_prefix_q_and_dir_name_is_from_dirs_inverse() {
        assert_eq!(Kind::from_dir("questions"), Some(Kind::Question));
        for kind in [
            Kind::Task,
            Kind::Epic,
            Kind::Story,
            Kind::Question,
            Kind::Reflexion,
            Kind::Ressource,
        ] {
            let dir = kind.dir_name().unwrap();
            assert_eq!(Kind::from_dir(dir), Some(kind));
        }
        assert_eq!(Kind::Unknown.dir_name(), None);
    }

    #[test]
    fn a_file_without_front_matter_has_a_missing_header_and_keeps_its_text() {
        let document = Document::parse("# Title\n\nBody\n");
        assert_eq!(document.header, Header::Missing);
        assert_eq!(document.body, "# Title\n\nBody\n");
    }

    #[test]
    fn reads_the_front_matter_and_the_body() {
        let document = Document::parse("---\nariane: 1\nid: T001\n---\n# Title\n");
        assert_eq!(document.version(), Some(1));
        assert_eq!(document.text("id"), Some("T001"));
        assert_eq!(document.body, "# Title\n");
    }

    #[test]
    fn a_list_key_gives_its_strings_and_anything_else_gives_none() {
        let document = Document::parse("---\nexternal: [monday:1, 2, monday:3]\nid: T001\n---\n");
        assert_eq!(document.texts("external"), ["monday:1", "monday:3"]);
        assert!(document.texts("id").is_empty());
        assert!(document.texts("missing").is_empty());
    }

    #[test]
    fn an_unclosed_front_matter_is_not_a_front_matter() {
        let document = Document::parse("---\nid: T001\n# Title\n");
        assert_eq!(document.header, Header::Missing);
    }

    #[test]
    fn a_scalar_front_matter_is_malformed() {
        let document = Document::parse("---\njust text\n---\n");
        assert!(matches!(document.header, Header::Malformed(_)));
    }

    #[test]
    fn rendering_keeps_unknown_keys_and_their_order() {
        let text = "---\nariane: 1\nzeta: kept\nid: T001\nmod: Takedowns\n---\nBody\n";
        let document = Document::parse(text);
        let rendered = render(document.mapping().unwrap(), &document.body).unwrap();
        assert_eq!(rendered, text);
    }

    #[test]
    fn a_rewritten_header_keeps_the_claim_keys_after_the_waiting_ones() {
        let text = "---\nariane: 3\nid: T1\nstatus: todo\nclaimed_by: hermes\ntouches:\n- src/api/\nexcludes:\n- T2\nasked_by: agent\n---\nBody\n";
        let document = Document::parse(text);
        let mut header = document.mapping().unwrap().clone();
        set_key(&mut header, "status", Some(Value::from("waiting")));
        set_key(
            &mut header,
            "waiting_for",
            Some(Value::Sequence(vec![Value::from("hermes")])),
        );
        set_key(
            &mut header,
            "waiting_since",
            Some(Value::from("2026-12-24")),
        );
        let rendered = render(&header, &document.body).unwrap();
        assert_eq!(
            rendered,
            "---\nariane: 3\nid: T1\nstatus: waiting\nwaiting_for:\n- hermes\nwaiting_since: 2026-12-24\nclaimed_by: hermes\ntouches:\n- src/api/\nexcludes:\n- T2\nasked_by: agent\n---\nBody\n"
        );
        set_key(&mut header, "claimed_by", None);
        set_key(
            &mut header,
            "claimed_by",
            Some(Value::from("agent:7f3c2a91")),
        );
        let rendered = render(&header, &document.body).unwrap();
        assert!(
            rendered.contains("waiting_since: 2026-12-24\nclaimed_by: agent:7f3c2a91\ntouches:"),
            "{rendered}"
        );
    }

    #[test]
    fn a_rewritten_header_keeps_the_history_as_written_between_closed_and_release() {
        let text = "---\nariane: 3\nid: T1\nstatus: in_progress\ncreated: 2026-12-20\nhistory:\n- 2026-12-20T09:00+01:00 todo ~\n- 2026-12-27T10:02+01:00 in_progress agent:3f2a/t072\nrelease: '1.0'\nclaimed_by: agent:3f2a/t072\n---\nBody\n";
        let document = Document::parse(text);
        assert_eq!(
            document.texts("history"),
            [
                "2026-12-20T09:00+01:00 todo ~",
                "2026-12-27T10:02+01:00 in_progress agent:3f2a/t072"
            ]
        );
        let mut header = document.mapping().unwrap().clone();
        assert_eq!(render(&header, &document.body).unwrap(), text);
        set_key(&mut header, "status", Some(Value::from("done")));
        set_key(&mut header, "claimed_by", None);
        set_key(&mut header, "closed", Some(Value::from("2026-12-28")));
        let rendered = render(&header, &document.body).unwrap();
        assert_eq!(
            rendered,
            "---\nariane: 3\nid: T1\nstatus: done\ncreated: 2026-12-20\nclosed: 2026-12-28\nhistory:\n- 2026-12-20T09:00+01:00 todo ~\n- 2026-12-27T10:02+01:00 in_progress agent:3f2a/t072\nrelease: '1.0'\n---\nBody\n"
        );
        let mut header = Document::parse(
            "---\nariane: 3\nid: T1\nstatus: todo\nclosed: 2026-12-28\nrelease: '1.0'\n---\n",
        )
        .mapping()
        .unwrap()
        .clone();
        set_key(
            &mut header,
            "history",
            Some(Value::Sequence(vec![Value::from(
                "2026-12-28T09:10+01:00 done",
            )])),
        );
        assert_eq!(
            render(&header, "").unwrap(),
            "---\nariane: 3\nid: T1\nstatus: todo\nclosed: 2026-12-28\nhistory:\n- 2026-12-28T09:10+01:00 done\nrelease: '1.0'\n---\n"
        );
    }

    #[test]
    fn a_scalar_line_is_set_in_place_keeping_every_other_byte() {
        let text = "---\nariane: 1\nid: T1\ntitle: 'Quoted title'\npriority: high\nexternal:\n- monday:1\ncreated: 2026-10-31\nowner: me\n---\n# Body\n";
        let inserted = set_scalar_line(text, "rank", Some("1000")).unwrap();
        assert_eq!(
            inserted,
            "---\nariane: 1\nid: T1\ntitle: 'Quoted title'\npriority: high\nrank: 1000\nexternal:\n- monday:1\ncreated: 2026-10-31\nowner: me\n---\n# Body\n"
        );
        let replaced = set_scalar_line(&inserted, "rank", Some("-500")).unwrap();
        assert!(replaced.contains("priority: high\nrank: -500\nexternal:"));
        assert_eq!(set_scalar_line(&replaced, "rank", None).unwrap(), text);
        let after_list =
            set_scalar_line("---\nid: T1\nrefs:\n  - ADR-0001\n---\n", "rank", Some("5"));
        assert_eq!(
            after_list.unwrap(),
            "---\nid: T1\nrank: 5\nrefs:\n  - ADR-0001\n---\n"
        );
        assert!(set_scalar_line("# no header\n", "rank", Some("5")).is_none());
    }
}
