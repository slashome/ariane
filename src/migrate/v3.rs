//! Migration 2 → 3: sizes become points of the Fibonacci sequence (ADR-0033).
//!
//! In an item, `size: XS`, `S`, `M`, `L` and `XL` become `size: 1`, `2`, `3`,
//! `5` and `8`, an unquoted integer; a size already written as a number, even
//! quoted (`size: '5'`), is written as the integer. In a `node.toml`, the
//! keys `XS` to `XL` of `[estimates]` are renamed `1` to `8` with their hours
//! kept, and a `default` naming one of them names the new size (`default =
//! "3"`), so that no roadmap moves. Every other byte stays as it was: the
//! lines are edited in place, never re-rendered. A `node.toml` has no
//! version: it is rewritten whenever its `[estimates]` still uses an old key.

use yaml_serde::Value;

use crate::estimate::Declaration;
use crate::item::{self, Document, Header};
use crate::schema::{LEGACY_SIZES, SIZES, legacy_size, read_size};
use crate::tree::Item;

use super::{Migration, Step};

/// The key this migration rewrites in an item.
const SIZE: &str = "size";

/// The migration from version 2 to version 3. It needs nothing from the tree:
/// each file is migrated on its own text.
pub struct TwoToThree;

/// The migration as seen by the engine.
impl Migration for TwoToThree {
    /// Version 2, sizes from `XS` to `XL`.
    fn source(&self) -> u64 {
        2
    }

    /// Raises `ariane` to 3 and writes `size` as the integer it stands for,
    /// editing those lines only. A `size` that stands for no size is left for
    /// `doctor` to report.
    ///
    /// Returns `Err` when the front-matter cannot be edited line by line, or
    /// when the edited header would read differently from the intended one.
    fn apply(&self, _item: &Item, text: &str) -> Result<Step, Vec<String>> {
        let document = Document::parse(text);
        let Header::Present(mapping) = &document.header else {
            return Err(vec!["the front-matter cannot be read as YAML".to_owned()]);
        };
        let mut edited = edit(text, "ariane", Some("3"))?;
        let mut expected = mapping.clone();
        expected.insert(Value::from("ariane"), Value::from(3_u64));
        let mut notes = Vec::new();
        if let Some(value) = mapping.get(SIZE).filter(|value| !value.is_null()) {
            match read_size(value) {
                Some(size) if value.as_u64() == Some(size) => {}
                Some(size) => {
                    edited = edit(&edited, SIZE, Some(&size.to_string()))?;
                    expected.insert(Value::from(SIZE), Value::from(size));
                }
                None => notes.push(format!(
                    "`size` names no size; left for `ariane doctor` ({})",
                    SIZES
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                )),
            }
        }
        let after = Document::parse(&edited);
        let same_keys = after.mapping().is_some_and(|after| {
            after.len() == expected.len()
                && expected
                    .iter()
                    .all(|(key, value)| after.get(key) == Some(value))
        });
        if !same_keys || after.body != document.body {
            return Err(vec![
                "`size` spans several lines; write it as the integer it stands for by hand"
                    .to_owned(),
            ]);
        }
        Ok(Step {
            text: edited,
            inferred: Vec::new(),
            notes,
        })
    }
}

/// Sets or removes one top-level scalar line of the front-matter.
fn edit(text: &str, key: &str, value: Option<&str>) -> Result<String, Vec<String>> {
    item::set_scalar_line(text, key, value).ok_or_else(|| {
        vec!["the front-matter is not opened and closed by plain `---` lines".to_owned()]
    })
}

/// Rewrites the `[estimates]` table of a `node.toml`'s `text`: the keys `XS`
/// to `XL` renamed `1` to `8`, and a `default` naming one of them rewritten
/// as the new size. `Ok(None)` when the table uses no old key, or when the
/// file does not parse, which `doctor` reports on its own.
///
/// Returns `Err` when the table is not written one key per line under its
/// `[estimates]` header, or names a size twice, once under each key.
pub fn estimates(text: &str) -> Result<Option<String>, Vec<String>> {
    let Some(before) = declaration(text) else {
        return Ok(None);
    };
    if before.legacy_keys().is_empty() {
        return Ok(None);
    }
    let mut inside = false;
    let mut edited = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with('[') {
            inside = table_name(trimmed) == Some("estimates");
            edited.push_str(line);
        } else if inside {
            edited.push_str(&rename(line));
        } else {
            edited.push_str(line);
        }
    }
    let renamed = declaration(&edited).is_some_and(|after| {
        after.legacy_keys().is_empty()
            && after.hours() == before.hours()
            && after.default_size() == before.default_size()
            && after.test_ratio == before.test_ratio
            && after.tester == before.tester
    });
    if renamed {
        Ok(Some(edited))
    } else {
        Err(vec![format!(
            "[estimates] is not written one key per line under its header, or gives a size twice; rename {} to {} by hand",
            LEGACY_SIZES.join(", "),
            SIZES[..LEGACY_SIZES.len()]
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        )])
    }
}

/// The `[estimates]` table `text` declares, `None` when the file does not parse.
fn declaration(text: &str) -> Option<Declaration> {
    toml::from_str::<crate::node::NodeFile>(text)
        .ok()
        .map(|file| file.estimates)
}

/// The name of the table a `[name]` header line opens; `None` for an array of
/// tables (`[[release]]`) or a line that is not a header.
fn table_name(line: &str) -> Option<&str> {
    let inner = line.strip_prefix('[')?;
    if inner.starts_with('[') {
        return None;
    }
    let name = inner.split(']').next()?.trim();
    Some(name.trim_matches(|quote| quote == '"' || quote == '\''))
}

/// One line of `[estimates]` with an old size key renamed, or an old size in
/// `default` rewritten; any other line unchanged.
fn rename(line: &str) -> String {
    let Some((key, value)) = line.split_once('=') else {
        return line.to_owned();
    };
    let name = key
        .trim()
        .trim_matches(|quote| quote == '"' || quote == '\'');
    if let Some(size) = legacy_size(name) {
        let indent = &key[..key.len() - key.trim_start().len()];
        let spacing = &key[key.trim_end().len()..];
        return format!("{indent}{size}{spacing}={value}");
    }
    if name != "default" {
        return line.to_owned();
    }
    let lead = &value[..value.len() - value.trim_start().len()];
    let rest = value.trim_start();
    let Some(quote) = rest
        .chars()
        .next()
        .filter(|quote| *quote == '"' || *quote == '\'')
    else {
        return line.to_owned();
    };
    let Some(close) = rest[1..].find(quote) else {
        return line.to_owned();
    };
    let Some(size) = legacy_size(rest[1..=close].trim()) else {
        return line.to_owned();
    };
    let tail = &rest[close + 2..];
    format!("{key}={lead}\"{size}\"{tail}")
}

/// Unit tests of migration 2 → 3.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::Tree;
    use crate::tree::fixture::Repo;

    /// Runs migration 2 → 3 on `text`, as the file `relative` of node `game`.
    fn migrate(relative: &str, text: &str) -> Result<Step, Vec<String>> {
        let repo = Repo::new();
        repo.write(&format!("game/{relative}"), text);
        let tree = Tree::load(repo.root()).unwrap();
        let item = tree
            .items
            .iter()
            .find(|item| item.relative.ends_with(relative))
            .unwrap();
        TwoToThree.apply(item, text)
    }

    #[test]
    fn each_old_size_becomes_the_size_at_its_place_and_every_other_byte_stays() {
        for (old, new) in [("XS", 1), ("S", 2), ("M", 3), ("L", 5), ("XL", 8)] {
            let before = format!(
                "---\nariane: 2\nnode: game\nid: T1\ntitle: 'A : b'\nstatus: todo\nsize: {old}\nimpact: high\nmod:   Smithing\n---\n\n# A\n\nBody  with  spaces\n"
            );
            let step = migrate("tasks/T1-a.md", &before).unwrap();
            assert_eq!(
                step.text,
                before.replacen("ariane: 2", "ariane: 3", 1).replacen(
                    &format!("size: {old}\n"),
                    &format!("size: {new}\n"),
                    1
                )
            );
        }
    }

    #[test]
    fn a_quoted_number_is_unquoted_and_an_integer_kept() {
        let step = migrate(
            "stories/S1-a.md",
            "---\nariane: 2\nnode: game\nid: S1\ntitle: A\nstatus: todo\nsize: '5'\n---\n",
        )
        .unwrap();
        assert!(step.text.contains("\nsize: 5\n"), "{}", step.text);
        let kept = "---\nariane: 2\nnode: game\nid: E1\ntitle: A\nstatus: todo\nsize: 13\n---\n";
        let step = migrate("epics/E1-a.md", kept).unwrap();
        assert_eq!(step.text, kept.replacen("ariane: 2", "ariane: 3", 1));
    }

    #[test]
    fn an_item_without_size_only_has_its_version_raised() {
        let before = "---\nariane: 2\nnode: game\nid: R1\ntitle: R\nstatus: open\n---\nR\n";
        let step = migrate("reflexions/R1-r.md", before).unwrap();
        assert_eq!(step.text, before.replacen("ariane: 2", "ariane: 3", 1));
    }

    #[test]
    fn a_size_that_names_no_size_is_left_for_doctor() {
        let before = "---\nariane: 2\nnode: game\nid: T1\ntitle: A\nstatus: todo\nsize: XXL\n---\n";
        let step = migrate("tasks/T1-a.md", before).unwrap();
        assert_eq!(step.text, before.replacen("ariane: 2", "ariane: 3", 1));
        assert!(step.notes[0].contains("names no size"));
    }

    #[test]
    fn the_estimates_keys_are_renamed_with_their_hours_and_comments() {
        let before = "# p\ndescription = \"p\"\n\n[estimates]\nXS = 1 # an hour\n  M=10\nXL = 40.5\ndefault = \"S\" # small\ntest_ratio = 0.5\n\n[[release]]\nname = \"1.0\"\n\n[fields.M]\ntype = \"string\"\n";
        let after = estimates(before).unwrap().unwrap();
        assert_eq!(
            after,
            "# p\ndescription = \"p\"\n\n[estimates]\n1 = 1 # an hour\n  3=10\n8 = 40.5\ndefault = \"2\" # small\ntest_ratio = 0.5\n\n[[release]]\nname = \"1.0\"\n\n[fields.M]\ntype = \"string\"\n"
        );
        let renamed = declaration(&after).unwrap();
        assert_eq!(
            renamed.hours(),
            [Some(1.0), None, Some(10.0), None, Some(40.5), None]
        );
        assert_eq!(renamed.default_size(), Some(2));
        assert_eq!(estimates(&after).unwrap(), None);
    }

    #[test]
    fn a_table_without_old_keys_or_a_file_that_does_not_parse_is_left_alone() {
        assert_eq!(
            estimates("[estimates]\n3 = 10\ndefault = \"5\"\n").unwrap(),
            None
        );
        assert_eq!(estimates("description = \"p\"\n").unwrap(), None);
        assert_eq!(estimates("[estimates\nM = 1\n").unwrap(), None);
    }

    #[test]
    fn a_size_given_twice_or_an_inline_table_needs_a_human() {
        assert!(estimates("[estimates]\nM = 10\n3 = 12\n").is_err());
        assert!(estimates("estimates = { M = 10 }\n").is_err());
    }
}
