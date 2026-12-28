//! Writing fresh item files (SPEC.md §1.4, ADR-0045): a header built in the
//! canonical key order of SPEC.md §1.3 ([`header`]), the next free id of its
//! kind in the node ([`next_ids`]), a file name of that id and a slug of its
//! title ([`new_item_file`]), and the first line of its `history`
//! ([`new_item_text`]), the way `ariane migrate` numbers ids and `ariane fix`
//! names files. `ariane ask`, `ariane answer` and `ariane new`
//! ([`command::run`]) share them.

pub mod command;

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use yaml_serde::{Mapping, Value};

use crate::item::{self, Kind};
use crate::node::{Category, Effective};
use crate::schema;
use crate::status::history::{self, Mark};
use crate::tree::{Item, NodePath, Tree};

/// The text an option gives: standard input for `-`, the text itself
/// otherwise.
///
/// # Errors
///
/// Fails when standard input cannot be read.
pub fn text_or_stdin(raw: &str) -> Result<String> {
    if raw != "-" {
        return Ok(raw.to_owned());
    }
    let mut text = String::new();
    std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)
        .context("reading the text from standard input")?;
    Ok(text)
}

/// Builds a fresh header mapping in the canonical key order of SPEC.md §1.3:
/// `entries` must already be in that order, and only the keys whose value is
/// `Some` are written.
pub fn header(entries: Vec<(&str, Option<Value>)>) -> Mapping {
    let mut mapping = Mapping::new();
    for (key, value) in entries {
        if let Some(value) = value {
            mapping.insert(Value::String(key.to_owned()), value);
        }
    }
    mapping
}

/// The digit width of an id allocated in a node without any id yet, the
/// three digits of SPEC.md §1.4's examples (`T038`) and of `ariane migrate`.
const DEFAULT_ID_WIDTH: usize = 3;

/// The next `count` free ids of `kind` in `node`, in order: the highest
/// number already used after the kind's prefix, archived items included,
/// then one more each (SPEC.md §1.4), written in the node's style
/// ([`id_width`]). Asking for several at once lets a single command create
/// more than one item without repeating an id the loaded tree does not know
/// about yet.
pub fn next_ids(tree: &Tree, node: &NodePath, kind: Kind, count: usize) -> Vec<String> {
    let prefix = schema::id_prefix(kind);
    let numerals: Vec<(char, &str)> = tree
        .items_within(Some(node))
        .filter(|item| item.node == *node)
        .filter_map(Item::id)
        .filter_map(numeral)
        .collect();
    let own: Vec<&str> = numerals
        .iter()
        .filter(|(letter, _)| *letter == prefix)
        .map(|(_, digits)| *digits)
        .collect();
    let width = if own.is_empty() {
        id_width(numerals.iter().map(|(_, digits)| *digits))
    } else {
        id_width(own.iter().copied())
    };
    let mut next = own
        .iter()
        .filter_map(|digits| digits.parse::<u32>().ok())
        .max()
        .unwrap_or(0)
        + 1;
    (0..count)
        .map(|_| {
            let id = format!("{prefix}{next:0width$}");
            next += 1;
            id
        })
        .collect()
}

/// The prefix letter and the digits of an id made of one letter followed by
/// digits, such as `('T', "038")` for `T038`; `None` for any other id.
fn numeral(id: &str) -> Option<(char, &str)> {
    let mut chars = id.chars();
    let letter = chars.next().filter(char::is_ascii_alphabetic)?;
    let digits = chars.as_str();
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())).then_some((letter, digits))
}

/// The digit width new ids take after the existing ones whose digits are
/// `digits`: the widest of those written with leading zeros (`T045` gives 3),
/// no padding when none is (`Q1` … `Q13` give 1), [`DEFAULT_ID_WIDTH`] when
/// there are none.
fn id_width<'a>(digits: impl Iterator<Item = &'a str>) -> usize {
    let mut any = false;
    let mut padded = 0;
    for numeral in digits {
        any = true;
        if numeral.len() > 1 && numeral.starts_with('0') {
            padded = padded.max(numeral.len());
        }
    }
    match (any, padded) {
        (false, _) => DEFAULT_ID_WIDTH,
        (true, 0) => 1,
        (true, width) => width,
    }
}

/// The next free id of `kind` in `node` (see [`next_ids`]).
pub fn next_id(tree: &Tree, node: &NodePath, kind: Kind) -> String {
    next_ids(tree, node, kind, 1).remove(0)
}

/// A lower-case, hyphenated slug of `title`, for the file name: common Latin
/// accented letters folded to their plain form, every other run of
/// characters that are not a letter or a digit becomes one `-`, trimmed at
/// both ends; `item` when nothing is left.
pub fn slug(title: &str) -> String {
    let mut slug = String::new();
    let mut last_was_dash = true;
    for ch in title.chars() {
        for folded in fold(ch).chars() {
            if folded.is_ascii_alphanumeric() {
                slug.push(folded.to_ascii_lowercase());
                last_was_dash = false;
            } else if !last_was_dash {
                slug.push('-');
                last_was_dash = true;
            }
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "item".to_owned()
    } else {
        slug.to_owned()
    }
}

/// `ch`'s plain letters, the common Latin accents it folds to (French,
/// Spanish, German) — `é` and `è` to `e`, `œ` to `oe`, and so on — or `ch`
/// itself, unfolded.
fn fold(ch: char) -> String {
    match ch {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => {
            "a".to_owned()
        }
        'ç' | 'Ç' => "c".to_owned(),
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => "e".to_owned(),
        'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => "i".to_owned(),
        'ñ' | 'Ñ' => "n".to_owned(),
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' => "o".to_owned(),
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => "u".to_owned(),
        'œ' | 'Œ' => "oe".to_owned(),
        'æ' | 'Æ' => "ae".to_owned(),
        other => other.to_string(),
    }
}

/// `target`'s reference as written from `from`: its bare id within the same
/// node, `<node>#<id>` across nodes, matching how a person writes it by hand
/// (SPEC.md §1.4).
pub fn short_reference(target: &Item, from: &NodePath) -> Option<String> {
    if target.node == *from {
        target.id().map(str::to_owned)
    } else {
        target.reference()
    }
}

/// The file a new item of `kind` takes in `node`: `<id>-<slug of title>.md`
/// under its item directory (SPEC.md §1.4).
///
/// # Errors
///
/// Fails for a kind without an item directory.
pub fn new_item_file(
    tree: &Tree,
    node: &NodePath,
    kind: Kind,
    id: &str,
    title: &str,
) -> Result<PathBuf> {
    let dir_name = kind
        .dir_name()
        .with_context(|| format!("{kind:?} has no item directory"))?;
    Ok(tree
        .node_dir(node)
        .join(dir_name)
        .join(format!("{id}-{}.md", slug(title))))
}

/// The text of a new item of `kind`: `header`, its `history` opened with the
/// line of its first status (ADR-0045), then `body`.
///
/// # Errors
///
/// Fails when the header cannot be rendered.
pub fn new_item_text(header: Mapping, kind: Kind, body: &str) -> Result<String> {
    let mut header = header;
    history::record(&mut header, kind, &Mark::default(), &history::now());
    item::render(&header, body)
}

/// Writes `text` as the new item file `file`, creating its directory if
/// needed and refusing to replace a file already there.
///
/// # Errors
///
/// Fails when the file exists, or when the directory or the file cannot be
/// written.
pub fn write_file(file: &Path, text: &str) -> Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let mut handle = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)
        .with_context(|| format!("creating {}", file.display()))?;
    handle
        .write_all(text.as_bytes())
        .with_context(|| format!("writing {}", file.display()))
}

/// Writes a new item file of `kind` in `node`, without a body, at
/// [`new_item_file`], with [`new_item_text`].
///
/// # Errors
///
/// Fails when the header cannot be rendered or the file cannot be written.
pub fn write_new_item(
    tree: &Tree,
    node: &NodePath,
    kind: Kind,
    id: &str,
    title: &str,
    header: Mapping,
) -> Result<PathBuf> {
    let file = new_item_file(tree, node, kind, id, title)?;
    write_file(&file, &new_item_text(header, kind, "")?)?;
    Ok(file)
}

/// The status a new task, story or epic takes when none is asked for: the
/// first of the node's effective workflow in the `backlog` category, else in
/// the `todo` category, else its first status at all.
pub fn initial_status(effective: &Effective) -> String {
    effective
        .workflow
        .iter()
        .find(|status| status.category == Category::Backlog)
        .or_else(|| {
            effective
                .workflow
                .iter()
                .find(|status| status.category == Category::Todo)
        })
        .or_else(|| effective.workflow.first())
        .map_or_else(|| "backlog".to_owned(), |status| status.id.clone())
}

/// Unit tests of id allocation, slugs and the initial status.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;

    #[test]
    fn the_next_id_follows_the_highest_already_used_archived_included() {
        let repo = Repo::new();
        repo.write("p/questions/Q3-a.md", "---\nid: Q3\n---\n")
            .write("p/archives/questions/Q5-b.md", "---\nid: Q5\n---\n")
            .write("q/questions/Q1-c.md", "---\nid: Q1\n---\n");
        let tree = Tree::load(repo.root()).unwrap();
        assert_eq!(next_id(&tree, &NodePath::new("p"), Kind::Question), "Q6");
        assert_eq!(next_id(&tree, &NodePath::new("q"), Kind::Question), "Q2");
        assert_eq!(next_id(&tree, &NodePath::new("r"), Kind::Question), "Q001");
        assert_eq!(
            next_ids(&tree, &NodePath::new("r"), Kind::Task, 3),
            ["T001", "T002", "T003"]
        );
    }

    #[test]
    fn the_next_id_keeps_the_zero_padding_of_the_node() {
        let repo = Repo::new();
        repo.write("p/tasks/T044-a.md", "---\nid: T044\n---\n")
            .write("p/archives/tasks/T009-b.md", "---\nid: T009\n---\n")
            .write("p/tasks/T45-c.md", "---\nid: T45\n---\n")
            .write("p/questions/Q1-d.md", "---\nid: Q1\n---\n")
            .write("p/questions/Q13-e.md", "---\nid: Q13\n---\n");
        let tree = Tree::load(repo.root()).unwrap();
        assert_eq!(
            next_ids(&tree, &NodePath::new("p"), Kind::Task, 2),
            ["T046", "T047"]
        );
        assert_eq!(next_id(&tree, &NodePath::new("p"), Kind::Question), "Q14");
    }

    #[test]
    fn a_first_id_of_its_kind_follows_the_other_ids_of_the_node() {
        let repo = Repo::new();
        repo.write("p/tasks/T012-a.md", "---\nid: T012\n---\n")
            .write("q/tasks/T7-b.md", "---\nid: T7\n---\n");
        let tree = Tree::load(repo.root()).unwrap();
        assert_eq!(next_id(&tree, &NodePath::new("p"), Kind::Question), "Q001");
        assert_eq!(next_id(&tree, &NodePath::new("q"), Kind::Question), "Q1");
    }

    #[test]
    fn padding_reaches_past_its_width_without_truncating() {
        assert_eq!(id_width(["098", "099"].into_iter()), 3);
        assert_eq!(id_width(["099", "100"].into_iter()), 3);
        assert_eq!(id_width(["100", "182"].into_iter()), 1);
        assert_eq!(id_width(std::iter::empty()), DEFAULT_ID_WIDTH);
        assert_eq!(numeral("T038"), Some(('T', "038")));
        assert_eq!(numeral("auth-1"), None);
        assert_eq!(numeral("T"), None);
    }

    #[test]
    fn a_slug_folds_accents_and_collapses_punctuation() {
        assert_eq!(
            slug("Comment identifier une entité ?"),
            "comment-identifier-une-entite"
        );
        assert_eq!(slug("Déjà vu : où, quand ?"), "deja-vu-ou-quand");
        assert_eq!(slug("!!!"), "item");
    }
}
