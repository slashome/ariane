//! Pointers: the links of an item's body that name a path of the node's host
//! repositories (SPEC.md §1.7, ADR-0041).
//!
//! A pointer is written in two ways: a Markdown link,
//! `[Delivery routes](docs/delivery/routes.md)`, or a shortcut reference with
//! no definition, `[docs/delivery/]`. Most links of a body are not pointers —
//! URLs, anchors, and links to other items of the content repository — so a
//! target is a pointer only when every rule of [`path_of`] holds and it does
//! not lead to a file of the content repository.
//!
//! Code blocks and code spans are not read: a path quoted as code is an
//! example, not a pointer.

use std::path::Path;

use serde::Serialize;

/// The directories of a node that hold items: a target starting with one of
/// them is a link inside the content repository, even a broken one.
const ITEM_DIRECTORIES: [&str; 8] = [
    "tasks",
    "epics",
    "stories",
    "questions",
    "reflexions",
    "ressources",
    "archives",
    "backlog",
];

/// One pointer of a body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pointer {
    /// The target as written, percent-escapes decoded and its `#` fragment
    /// kept, as the interface matches it against the links it renders.
    pub target: String,
    /// The path it names in a host repository: no fragment, no trailing `/`.
    pub path: String,
    /// Whether it is written as a shortcut reference, `[docs/delivery/]`.
    pub shortcut: bool,
}

/// The pointers of `body`, an item's Markdown body, in order of appearance,
/// each target once.
///
/// `in_content` tells whether a target, relative to the item's file, leads to
/// an existing path of the content repository: such a target is an ordinary
/// link, not a pointer.
pub fn pointers(body: &str, in_content: impl Fn(&str) -> bool) -> Vec<Pointer> {
    let prose = without_code(body);
    let definitions = definitions(&prose);
    let mut found: Vec<Pointer> = Vec::new();
    for (target, shortcut) in candidates(&prose) {
        if shortcut && definitions.contains(&target.to_lowercase()) {
            continue;
        }
        let decoded = percent_decoded(&target);
        let Some(path) = path_of(&decoded) else {
            continue;
        };
        if in_content(&decoded) || found.iter().any(|pointer| pointer.target == decoded) {
            continue;
        }
        found.push(Pointer {
            target: decoded,
            path,
            shortcut,
        });
    }
    found
}

/// The pointers of the item file at `file`, whose body is `body`: a target
/// that leads to an existing path next to the file is left out.
pub fn of_item(file: &Path, body: &str) -> Vec<Pointer> {
    let directory = file.parent().unwrap_or(Path::new("."));
    pointers(body, |target| {
        let plain = target.split('#').next().unwrap_or(target);
        directory.join(plain).exists()
    })
}

/// The host path a link target names, or `None` when the target is no pointer.
///
/// The target is a pointer when it has no URL scheme (`https:`, `mailto:`), does
/// not start with `#`, `/`, `~`, `./` or `../`, holds at least one `/`, has no
/// empty, `.` or `..` segment before its last `/`, no whitespace and no `\`,
/// and its first segment is not an item directory (`tasks`, `ressources`…).
/// The `#` fragment and a trailing `/` are dropped from the path.
pub fn path_of(target: &str) -> Option<String> {
    let plain = target.split('#').next().unwrap_or(target);
    if plain.is_empty()
        || has_scheme(plain)
        || plain.starts_with(['/', '~', '#'])
        || plain.starts_with("./")
        || plain.starts_with("../")
        || !plain.contains('/')
        || plain
            .chars()
            .any(|character| character.is_whitespace() || character == '\\')
    {
        return None;
    }
    let trimmed = plain.strip_suffix('/').unwrap_or(plain);
    let segments: Vec<&str> = trimmed.split('/').collect();
    if segments
        .iter()
        .any(|segment| segment.is_empty() || *segment == "." || *segment == "..")
    {
        return None;
    }
    if ITEM_DIRECTORIES.contains(&segments[0]) {
        return None;
    }
    Some(trimmed.to_owned())
}

/// Whether `target` starts with a URL scheme such as `https:` or `mailto:`.
fn has_scheme(target: &str) -> bool {
    let Some((scheme, _)) = target.split_once(':') else {
        return false;
    };
    let mut characters = scheme.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
        })
}

/// `body` with its fenced code blocks and code spans blanked out, line breaks
/// kept, so that nothing quoted as code is read as a link.
fn without_code(body: &str) -> String {
    let mut prose = String::with_capacity(body.len());
    let mut fence: Option<String> = None;
    for line in body.split_inclusive('\n') {
        let opening = fence_of(line);
        match (&fence, opening) {
            (None, Some(marker)) => {
                fence = Some(marker);
                prose.push('\n');
            }
            (Some(open), Some(marker)) if marker.starts_with(open.as_str()) => {
                fence = None;
                prose.push('\n');
            }
            (Some(_), _) => prose.push('\n'),
            (None, None) => prose.push_str(&without_spans(line)),
        }
    }
    prose
}

/// The fence a line opens or closes, ```` ``` ```` or `~~~` and longer, when it
/// is one: up to three spaces, then three or more of the same character.
fn fence_of(line: &str) -> Option<String> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = line.trim_start_matches(' ');
    let marker = rest
        .chars()
        .next()
        .filter(|first| *first == '`' || *first == '~')?;
    let run = rest
        .chars()
        .take_while(|character| *character == marker)
        .count();
    (run >= 3).then(|| marker.to_string().repeat(run))
}

/// `line` with each code span — a run of backticks, its text, and the same run
/// again — replaced by spaces.
fn without_spans(line: &str) -> String {
    let characters: Vec<char> = line.chars().collect();
    let mut kept = String::with_capacity(line.len());
    let mut index = 0;
    while index < characters.len() {
        if characters[index] != '`' {
            kept.push(characters[index]);
            index += 1;
            continue;
        }
        let run = characters[index..]
            .iter()
            .take_while(|character| **character == '`')
            .count();
        match closing_run(&characters, index + run, run) {
            Some(end) => {
                kept.extend(std::iter::repeat_n(' ', end + run - index));
                index = end + run;
            }
            None => {
                kept.extend(&characters[index..index + run]);
                index += run;
            }
        }
    }
    kept
}

/// The index where a run of exactly `run` backticks starts at or after `from`.
fn closing_run(characters: &[char], from: usize, run: usize) -> Option<usize> {
    let mut index = from;
    while index < characters.len() {
        if characters[index] == '`' {
            let length = characters[index..]
                .iter()
                .take_while(|character| **character == '`')
                .count();
            if length == run {
                return Some(index);
            }
            index += length;
        } else {
            index += 1;
        }
    }
    None
}

/// The labels of the reference definitions of `prose`, `[label]: target`,
/// lowercased: a shortcut reference to one of them is an ordinary link.
fn definitions(prose: &str) -> Vec<String> {
    prose
        .lines()
        .filter_map(|line| {
            let rest = line.trim_start().strip_prefix('[')?;
            let (label, after) = rest.split_once(']')?;
            after.starts_with(':').then(|| label.to_lowercase())
        })
        .collect()
}

/// Every link target of `prose`, with whether it is written as a shortcut
/// reference: the destination of an inline link `[text](target)`, and the
/// label of a bracketed text followed by neither `(`, `[` nor `:`. Images are
/// left out, and so is a bracket escaped with `\` or following a `]`.
fn candidates(prose: &str) -> Vec<(String, bool)> {
    let characters: Vec<char> = prose.chars().collect();
    let mut found = Vec::new();
    let mut index = 0;
    while index < characters.len() {
        if characters[index] != '[' || is_escaped(&characters, index) {
            index += 1;
            continue;
        }
        let Some(close) = closing_bracket(&characters, index) else {
            index += 1;
            continue;
        };
        let before = index.checked_sub(1).map(|previous| characters[previous]);
        let after = characters.get(close + 1).copied();
        if after == Some('(') {
            if let Some((destination, end)) = destination(&characters, close + 2) {
                if before != Some('!') {
                    found.push((destination, false));
                }
                index = end;
                continue;
            }
        } else if !matches!(after, Some('[' | ':')) && !matches!(before, Some(']' | '!')) {
            let label: String = characters[index + 1..close].iter().collect();
            if !label.is_empty() {
                found.push((label, true));
            }
        }
        index += 1;
    }
    found
}

/// Whether the character at `index` is escaped by an odd run of backslashes.
fn is_escaped(characters: &[char], index: usize) -> bool {
    characters[..index]
        .iter()
        .rev()
        .take_while(|character| **character == '\\')
        .count()
        % 2
        == 1
}

/// The `]` that closes the `[` at `open`, nested brackets counted, on the
/// same line.
fn closing_bracket(characters: &[char], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, character) in characters.iter().enumerate().skip(open) {
        match character {
            '\n' => return None,
            '[' if !is_escaped(characters, index) => depth += 1,
            ']' if !is_escaped(characters, index) => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

/// The destination of an inline link whose `(` precedes `start`, and the index
/// after its closing `)`: `<…>` as is, or the text up to a space or the `)`
/// that balances the parentheses.
fn destination(characters: &[char], start: usize) -> Option<(String, usize)> {
    let mut index = start;
    while characters.get(index) == Some(&' ') {
        index += 1;
    }
    if characters.get(index) == Some(&'<') {
        let end = characters[index..]
            .iter()
            .position(|character| matches!(character, '>' | '\n'))?
            + index;
        if characters[end] != '>' {
            return None;
        }
        let close = characters[end..]
            .iter()
            .position(|character| *character == ')')?
            + end;
        return Some((characters[index + 1..end].iter().collect(), close + 1));
    }
    let mut depth = 0usize;
    let mut target = String::new();
    while let Some(&character) = characters.get(index) {
        match character {
            '(' => depth += 1,
            ')' if depth == 0 => break,
            ')' => depth -= 1,
            ' ' | '\n' => break,
            _ => {}
        }
        target.push(character);
        index += 1;
    }
    let close = characters[index..]
        .iter()
        .position(|character| matches!(character, ')' | '\n'))?
        + index;
    (characters[close] == ')').then_some((target, close + 1))
}

/// `text` with its `%XX` escapes decoded; an escape that does not form valid
/// UTF-8 is kept as written.
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && let Some(byte) = bytes
                .get(index + 1..index + 3)
                .and_then(|hex| std::str::from_utf8(hex).ok())
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            decoded.push(byte);
            index += 3;
            continue;
        }
        decoded.push(bytes[index]);
        index += 1;
    }
    String::from_utf8(decoded).unwrap_or_else(|_| text.to_owned())
}

/// Unit tests of reading pointers.
#[cfg(test)]
mod tests {
    use super::*;

    fn targets(body: &str) -> Vec<String> {
        pointers(body, |_| false)
            .into_iter()
            .map(|pointer| pointer.target)
            .collect()
    }

    #[test]
    fn a_link_or_a_shortcut_to_a_host_path_is_a_pointer() {
        let found = pointers(
            "See [the routes](docs/delivery/routes.md) and [docs/delivery/].\n",
            |_| false,
        );
        assert_eq!(
            found,
            [
                Pointer {
                    target: "docs/delivery/routes.md".to_owned(),
                    path: "docs/delivery/routes.md".to_owned(),
                    shortcut: false,
                },
                Pointer {
                    target: "docs/delivery/".to_owned(),
                    path: "docs/delivery".to_owned(),
                    shortcut: true,
                },
            ]
        );
    }

    #[test]
    fn urls_anchors_and_links_to_items_are_not_pointers() {
        let body = "[a](https://example.com/x/y) [b](mailto:hermes@olympus.example) [c](#notes) \
                    [d](../tasks/T001-x.md) [e](./ressources/D001-x.md) [f](/etc/passwd) \
                    [g](T002-sibling.md) [h](tasks/T003-x.md) [i](archives/tasks/T004-x.md) \
                    [j](~/notes/x.md) [k](docs/../secret)";
        assert!(targets(body).is_empty(), "{:?}", targets(body));
        assert!(targets("[l](docs//x)").is_empty());
    }

    #[test]
    fn a_target_that_leads_into_the_content_repository_is_an_ordinary_link() {
        let found = pointers(
            "[child](express/stories/S001-x.md) [doc](docs/a.md)",
            |target| target.starts_with("express/"),
        );
        assert_eq!(
            found
                .iter()
                .map(|pointer| pointer.path.as_str())
                .collect::<Vec<_>>(),
            ["docs/a.md"]
        );
    }

    #[test]
    fn code_is_not_read() {
        let body = "Write `[docs/x/]` or:\n\n```md\n[routes](docs/routes.md)\n```\n\n~~~\n[docs/y/]\n~~~\nThen [docs/z/].\n";
        assert_eq!(targets(body), ["docs/z/"]);
    }

    #[test]
    fn brackets_that_are_not_shortcut_references_are_skipped() {
        let body = "- [ ] todo\n- [x] done\n[^1] [docs/a/][ref] [ref]: https://x.example\n\
                    ![diagram](docs/diagram.png) \\[docs/escaped/] [a b/c] [docs/defined/]\n\n\
                    [docs/defined/]: https://example.com\n";
        assert!(targets(body).is_empty(), "{:?}", targets(body));
    }

    #[test]
    fn a_fragment_is_kept_in_the_target_and_dropped_from_the_path() {
        let found = pointers(
            "[Steps](docs/run.md#steps) [x](<docs/with space.md>)",
            |_| false,
        );
        assert_eq!(found[0].target, "docs/run.md#steps");
        assert_eq!(found[0].path, "docs/run.md");
        assert!(found.get(1).is_none(), "a space is never in a pointer");
    }

    #[test]
    fn escapes_are_decoded_and_each_target_counted_once() {
        let found = pointers(
            "[a](docs/caf%C3%A9.md) [b](docs/café.md) [docs/café.md]",
            |_| false,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, "docs/café.md");
    }

    #[test]
    fn a_link_with_a_title_or_parentheses_reads_its_destination() {
        assert_eq!(
            targets("[a](docs/a(1).md \"title\") [b](docs/b.md)"),
            ["docs/a(1).md", "docs/b.md"]
        );
    }

    #[test]
    fn the_path_rules_name_what_a_pointer_is() {
        assert_eq!(path_of("docs/x/").as_deref(), Some("docs/x"));
        assert_eq!(
            path_of(".github/workflows/ci.yml").as_deref(),
            Some(".github/workflows/ci.yml")
        );
        for refused in [
            "README.md",
            "",
            "/docs/x",
            "C:/x",
            "docs\\x",
            "tasks/T1.md",
            "a/./b",
        ] {
            assert_eq!(path_of(refused), None, "{refused}");
        }
    }
}
