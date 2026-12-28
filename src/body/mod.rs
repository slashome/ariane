//! Writing an item's body through the CLI (SPEC.md §1.3 *Writing the body*,
//! ADR-0049): a block appended at the end ([`Edit::Append`]), a block added
//! under a `## <heading>` section, the section created at the end when the
//! body has none ([`Edit::Section`]), or the whole body replaced, its leading
//! `# ` heading kept ([`Edit::Replace`]). [`edit`] computes the new body;
//! `ariane body` ([`command::run`]) checks and writes it.

pub mod command;

/// What `ariane body` is asked to do to the body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// Adds the text as a block at the end of the body.
    Append(String),
    /// Adds the text at the end of the `## <heading>` section.
    Section {
        /// The section's title, without its `##`.
        heading: String,
        /// The block to add.
        text: String,
    },
    /// Replaces the body, its leading `# ` heading kept.
    Replace(String),
}

/// What [`edit`] did to the body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The block was appended at the end.
    Appended,
    /// The section did not exist and was created at the end with the block.
    SectionCreated,
    /// The block was added at the end of the existing section.
    SectionExtended,
    /// The body was replaced; `heading_kept` when its leading heading stayed.
    Replaced {
        /// Whether the body had a leading `# ` heading, kept above the text.
        heading_kept: bool,
    },
}

impl Outcome {
    /// The mode's name in the JSON output.
    pub fn mode(self) -> &'static str {
        match self {
            Outcome::Appended => "append",
            Outcome::SectionCreated | Outcome::SectionExtended => "section",
            Outcome::Replaced { .. } => "replace",
        }
    }
}

/// The new body `change` makes of `body`, and what it did.
///
/// # Errors
///
/// The reason, when the text to add is empty, the heading is empty or spans
/// several lines, or the replacing text opens on a `# ` heading other than
/// the one the body keeps.
pub fn edit(body: &str, change: &Edit) -> Result<(String, Outcome), String> {
    match change {
        Edit::Append(text) => {
            let text = block(text)?;
            Ok((appended(body, &text), Outcome::Appended))
        }
        Edit::Section { heading, text } => {
            let heading = section_title(heading)?;
            let text = block(text)?;
            Ok(in_section(body, &heading, &text))
        }
        Edit::Replace(text) => replaced(body, text),
    }
}

/// The text of a block, its surrounding blank lines and trailing spaces
/// removed.
///
/// # Errors
///
/// The reason, when nothing is left.
fn block(text: &str) -> Result<String, String> {
    let text = trimmed(text);
    if text.is_empty() {
        return Err("the text is empty".to_owned());
    }
    Ok(text)
}

/// `text` without its leading blank lines and its trailing whitespace.
fn trimmed(text: &str) -> String {
    let start = text
        .split_inclusive('\n')
        .take_while(|line| line.trim().is_empty())
        .map(str::len)
        .sum::<usize>();
    text[start..].trim_end().to_owned()
}

/// The title of a section as given, its leading `#` marks dropped.
///
/// # Errors
///
/// The reason, when it is empty or spans several lines.
fn section_title(raw: &str) -> Result<String, String> {
    let title = raw.trim().trim_start_matches('#').trim();
    if title.is_empty() {
        return Err("the section's heading is empty".to_owned());
    }
    if title.contains('\n') {
        return Err("the section's heading spans several lines".to_owned());
    }
    Ok(title.to_owned())
}

/// The body framed as an item file holds it: a blank line after the header,
/// the content, a final newline; empty when the content is.
fn framed(content: &str) -> String {
    if content.trim().is_empty() {
        String::new()
    } else {
        format!("\n{content}\n")
    }
}

/// `body` with `text` appended as its last block, one blank line before it.
fn appended(body: &str, text: &str) -> String {
    let kept = body.trim_end();
    if kept.trim().is_empty() {
        framed(text)
    } else {
        format!("{kept}\n\n{text}\n")
    }
}

/// A heading of the body, outside fenced code: where its line starts, its
/// level and its title.
struct Heading<'a> {
    start: usize,
    level: usize,
    title: &'a str,
}

/// The ATX headings of `body`, in order, those inside fenced code blocks left
/// out.
fn headings(body: &str) -> Vec<Heading<'_>> {
    let mut found = Vec::new();
    let mut fence: Option<&str> = None;
    let mut offset = 0;
    for line in body.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let content = line.trim_end_matches(['\n', '\r']);
        let unindented = content.trim_start();
        if let Some(marker) = fence {
            if unindented.starts_with(marker) {
                fence = None;
            }
            continue;
        }
        if unindented.starts_with("```") {
            fence = Some("```");
            continue;
        }
        if unindented.starts_with("~~~") {
            fence = Some("~~~");
            continue;
        }
        if let Some(heading) = heading(content) {
            found.push(Heading {
                start,
                level: heading.0,
                title: heading.1,
            });
        }
    }
    found
}

/// The level and title of an ATX heading line, `None` for another line.
fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.chars().take_while(|ch| *ch == '#').count();
    if level == 0 || level > 6 {
        return None;
    }
    let rest = &line[level..];
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    Some((level, rest.trim().trim_end_matches('#').trim_end()))
}

/// `body` with `text` added at the end of its first `## <heading>` section,
/// before the next heading of level 1 or 2, or with that section created at
/// the end when the body has none.
fn in_section(body: &str, heading: &str, text: &str) -> (String, Outcome) {
    let found = headings(body);
    let Some(position) = found
        .iter()
        .position(|candidate| candidate.level == 2 && candidate.title == heading)
    else {
        let section = format!("## {heading}\n\n{text}");
        return (appended(body, &section), Outcome::SectionCreated);
    };
    let end = found[position + 1..]
        .iter()
        .find(|next| next.level <= 2)
        .map_or(body.len(), |next| next.start);
    let (section, rest) = body.split_at(end);
    let section = format!("{}\n\n{text}\n", section.trim_end());
    let body = if rest.is_empty() {
        section
    } else {
        format!("{section}\n{rest}")
    };
    (body, Outcome::SectionExtended)
}

/// The leading `# ` heading of `body`: its first line that is not blank,
/// when it is a heading of level 1.
fn leading_heading(body: &str) -> Option<&str> {
    let line = body.lines().find(|line| !line.trim().is_empty())?;
    let line = line.trim_end();
    matches!(heading(line), Some((1, _))).then_some(line)
}

/// `body` replaced by `text`, its leading `# ` heading kept above it. A text
/// that opens on that same heading is not given it twice.
///
/// # Errors
///
/// The reason, when the body keeps a heading and the text opens on another.
fn replaced(body: &str, text: &str) -> Result<(String, Outcome), String> {
    let mut text = trimmed(text);
    let Some(kept) = leading_heading(body) else {
        return Ok((
            framed(&text),
            Outcome::Replaced {
                heading_kept: false,
            },
        ));
    };
    if let Some(given) = leading_heading(&text) {
        if given != kept {
            return Err(format!(
                "the body keeps its heading `{kept}`: give the text without `{given}`"
            ));
        }
        let rest = trimmed(&text[given.len()..]);
        text = rest;
    }
    let content = if text.is_empty() {
        kept.to_owned()
    } else {
        format!("{kept}\n\n{text}")
    };
    Ok((framed(&content), Outcome::Replaced { heading_kept: true }))
}

/// Unit tests of the three ways to write a body.
#[cfg(test)]
mod tests {
    use super::*;

    fn applied(body: &str, change: &Edit) -> (String, Outcome) {
        edit(body, change).unwrap()
    }

    fn section(heading: &str, text: &str) -> Edit {
        Edit::Section {
            heading: heading.to_owned(),
            text: text.to_owned(),
        }
    }

    #[test]
    fn a_block_is_appended_after_one_blank_line() {
        assert_eq!(
            applied(
                "\nFirst.\n\n\n",
                &Edit::Append("\n\nSecond.  \n".to_owned())
            ),
            ("\nFirst.\n\nSecond.\n".to_owned(), Outcome::Appended)
        );
        assert_eq!(
            applied("", &Edit::Append("- [x] done".to_owned())).0,
            "\n- [x] done\n"
        );
        assert_eq!(applied("\n\n", &Edit::Append("A".to_owned())).0, "\nA\n");
    }

    #[test]
    fn an_empty_text_is_refused() {
        assert!(edit("\nA\n", &Edit::Append(" \n\n".to_owned())).is_err());
        assert!(edit("\nA\n", &section("Progress", "")).is_err());
        assert!(edit("\nA\n", &section("##  ", "x")).is_err());
        assert!(edit("\nA\n", &section("A\nB", "x")).is_err());
    }

    #[test]
    fn a_missing_section_is_created_at_the_end() {
        assert_eq!(
            applied("\nIntro.\n", &section("Progress", "Started.")),
            (
                "\nIntro.\n\n## Progress\n\nStarted.\n".to_owned(),
                Outcome::SectionCreated
            )
        );
        assert_eq!(
            applied("", &section("## Progress", "Started.")).0,
            "\n## Progress\n\nStarted.\n"
        );
    }

    #[test]
    fn a_block_lands_at_the_end_of_its_section_before_the_next_one() {
        let body = "\n# T1 — A\n\n## Progress\n\nOne.\n\n### Detail\n\nd\n\n## Notes\n\nn\n";
        assert_eq!(
            applied(body, &section("Progress", "Two.")),
            (
                "\n# T1 — A\n\n## Progress\n\nOne.\n\n### Detail\n\nd\n\nTwo.\n\n## Notes\n\nn\n"
                    .to_owned(),
                Outcome::SectionExtended
            )
        );
        assert_eq!(
            applied("\n## Progress\n\nOne.\n", &section("Progress", "Two.")).0,
            "\n## Progress\n\nOne.\n\nTwo.\n"
        );
    }

    #[test]
    fn a_heading_inside_fenced_code_is_not_a_section() {
        let body = "\n```md\n## Progress\n```\n";
        assert_eq!(
            applied(body, &section("Progress", "Real.")),
            (
                "\n```md\n## Progress\n```\n\n## Progress\n\nReal.\n".to_owned(),
                Outcome::SectionCreated
            )
        );
    }

    #[test]
    fn replacing_keeps_the_leading_heading() {
        let body = "\n# T1 — A\n\nOld text.\n\n## Old\n\nx\n";
        assert_eq!(
            applied(body, &Edit::Replace("New text.".to_owned())),
            (
                "\n# T1 — A\n\nNew text.\n".to_owned(),
                Outcome::Replaced { heading_kept: true }
            )
        );
        assert_eq!(
            applied(body, &Edit::Replace("# T1 — A\n\nNew text.".to_owned())).0,
            "\n# T1 — A\n\nNew text.\n"
        );
        assert_eq!(
            applied(body, &Edit::Replace(String::new())).0,
            "\n# T1 — A\n"
        );
        assert!(edit(body, &Edit::Replace("# Other\n\nx".to_owned())).is_err());
    }

    #[test]
    fn replacing_a_body_without_heading_writes_the_text_alone() {
        assert_eq!(
            applied("\nOld.\n", &Edit::Replace("# Mine\n\nNew.".to_owned())),
            (
                "\n# Mine\n\nNew.\n".to_owned(),
                Outcome::Replaced {
                    heading_kept: false
                }
            )
        );
        assert_eq!(applied("\nOld.\n", &Edit::Replace("  \n".to_owned())).0, "");
    }

    #[test]
    fn a_heading_of_level_two_is_not_kept_as_the_leading_heading() {
        assert_eq!(
            applied("\n## Why\n\nx\n", &Edit::Replace("New.".to_owned())).0,
            "\nNew.\n"
        );
    }
}
