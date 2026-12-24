//! `ariane hook claude-code` before a shell command: names the agent to the
//! commands that write who holds a task.
//!
//! Claude Code gives a Bash command its session id (`CLAUDE_CODE_SESSION_ID`)
//! but not the id of the subagent that runs it, which only the hooks receive
//! (`agent_id`). As a `PreToolUse` hook on `Bash`, Ariane reads both and
//! returns the command with `--as agent:<session>` or
//! `--as agent:<session>/<agent>` appended to each `ariane` call of
//! [`IDENTIFIED`], through `updatedInput`, without deciding the permission:
//! the command then goes through the user's permission rules as written.
//!
//! The line is rewritten only where it can be read safely: a line holding a
//! command substitution or a here-document is left as it is, and so is a call
//! that already passes `--as`. The command then fails with the reason
//! [`crate::claimant`] gives, never with a wrong holder.

use serde_json::{Value, json};

use crate::claimant::Claimant;

/// The commands of `ariane` that need to know who is calling.
pub const IDENTIFIED: [&str; 4] = ["claim", "unclaim", "next", "whoami"];

/// The global options of `ariane` that take a value.
const VALUED_OPTIONS: [&str; 2] = ["--repo", "--as"];

/// What to answer Claude Code before the command `input` of the agent
/// `session` (and subagent `agent`) runs: `None` to leave it unchanged.
pub fn before(session: &str, agent: Option<&str>, input: &Value) -> Option<Value> {
    let claimant = Claimant::agent(session, agent)?;
    let command = input.get("command")?.as_str()?;
    let rewritten = name_the_agent(command, &claimant.to_string())?;
    let mut updated = input.as_object()?.clone();
    updated.insert("command".to_owned(), Value::String(rewritten));
    Some(json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "updatedInput": updated,
        }
    }))
}

/// `line` with ` --as <claimant>` appended to each `ariane` call of
/// [`IDENTIFIED`] that does not pass `--as` yet; `None` when no call is
/// changed or the line cannot be read safely.
pub fn name_the_agent(line: &str, claimant: &str) -> Option<String> {
    if line.contains('`') || line.contains("$(") || line.contains("<<") {
        return None;
    }
    let mut output = String::with_capacity(line.len() + 64);
    let mut changed = false;
    let mut start = 0;
    for (end, next) in segments(line) {
        let segment = &line[start..end];
        output.push_str(segment);
        if needs_identity(segment) {
            let kept = segment.trim_end().len();
            output.truncate(output.len() - (segment.len() - kept));
            output.push_str(" --as ");
            output.push_str(claimant);
            output.push_str(&segment[kept..]);
            changed = true;
        }
        output.push_str(&line[end..next]);
        start = next;
    }
    changed.then_some(output)
}

/// The simple commands of `line`, as `(end, next)`: the command runs from the
/// previous `next` to `end`, and what lies between `end` and `next` is a
/// separator or a comment. Separators inside quotes, and `&` in a redirection
/// (`2>&1`, `&>`), are not separators.
fn segments(line: &str) -> Vec<(usize, usize)> {
    let bytes = line.as_bytes();
    let mut found = Vec::new();
    let mut quote: Option<u8> = None;
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(open) = quote {
            if byte == b'\\' && open == b'"' {
                index += 1;
            } else if byte == open {
                quote = None;
            }
            index += 1;
            continue;
        }
        let previous = index.checked_sub(1).map(|at| bytes[at]);
        match byte {
            b'\'' | b'"' => quote = Some(byte),
            b'\\' => index += 1,
            b'#' if previous.is_none_or(|previous| previous.is_ascii_whitespace()) => {
                let end = line[index..].find('\n').map_or(line.len(), |at| index + at);
                found.push((index, end));
                index = end;
                continue;
            }
            b'&' if matches!(previous, Some(b'>' | b'<'))
                || bytes.get(index + 1) == Some(&b'>') => {}
            b'&' | b'|' | b';' | b'\n' | b'(' | b')' => {
                let mut next = index + 1;
                while next < bytes.len() && matches!(bytes[next], b'&' | b'|' | b';' | b'\n') {
                    next += 1;
                }
                found.push((index, next));
                index = next;
                continue;
            }
            _ => {}
        }
        index += 1;
    }
    found.push((line.len(), line.len()));
    found
}

/// Whether the simple command `segment` is an `ariane` call of [`IDENTIFIED`]
/// without `--as`.
fn needs_identity(segment: &str) -> bool {
    let mut words: Vec<&str> = segment
        .split_whitespace()
        .skip_while(|word| is_assignment(word))
        .collect();
    if words.first() == Some(&"rtk") {
        let wrapper = if words.get(1) == Some(&"proxy") { 2 } else { 1 };
        words.drain(..wrapper.min(words.len()));
    }
    let Some(program) = words.first() else {
        return false;
    };
    if program.trim_matches(['"', '\'']).rsplit('/').next() != Some("ariane") {
        return false;
    }
    if words
        .iter()
        .any(|word| *word == "--as" || word.starts_with("--as="))
    {
        return false;
    }
    let mut rest = words[1..].iter();
    while let Some(word) = rest.next() {
        if VALUED_OPTIONS.contains(word) {
            rest.next();
        } else if !word.starts_with('-') {
            return IDENTIFIED.contains(word);
        }
    }
    false
}

/// Whether `word` sets a variable for the command, `NAME=value`.
fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty()
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !name.starts_with(|c: char| c.is_ascii_digit())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const AGENT: &str = "agent:s1/a1";

    fn named(line: &str) -> Option<String> {
        name_the_agent(line, AGENT)
    }

    #[test]
    fn the_commands_that_name_a_holder_get_the_agent() {
        assert_eq!(
            named("ariane claim acme/web#T004").as_deref(),
            Some("ariane claim acme/web#T004 --as agent:s1/a1")
        );
        assert_eq!(
            named("ariane next acme/web --claim --json").as_deref(),
            Some("ariane next acme/web --claim --json --as agent:s1/a1")
        );
        assert_eq!(
            named("ariane --repo ~/c unclaim T004 --force").as_deref(),
            Some("ariane --repo ~/c unclaim T004 --force --as agent:s1/a1")
        );
        assert_eq!(
            named("./target/debug/ariane whoami").as_deref(),
            Some("./target/debug/ariane whoami --as agent:s1/a1")
        );
    }

    #[test]
    fn other_commands_are_left_alone() {
        assert_eq!(named("ariane tasks --json"), None);
        assert_eq!(named("ariane focus acme/web#T004"), None);
        assert_eq!(named("ariane --repo claim tasks"), None);
        assert_eq!(named("echo ariane claim T004"), None);
        assert_eq!(named("git commit -m 'ariane claim'"), None);
    }

    #[test]
    fn each_call_of_a_compound_line_is_named_in_place() {
        assert_eq!(
            named("cd ~/c && ariane claim T004 2>&1 | tail -3; ariane whoami\nariane tasks")
                .as_deref(),
            Some(
                "cd ~/c && ariane claim T004 2>&1 --as agent:s1/a1 | tail -3; ariane whoami --as agent:s1/a1\nariane tasks"
            )
        );
        assert_eq!(
            named("(ariane claim T004) && echo ok").as_deref(),
            Some("(ariane claim T004 --as agent:s1/a1) && echo ok")
        );
        assert_eq!(
            named("ariane claim T004 &> log").as_deref(),
            Some("ariane claim T004 &> log --as agent:s1/a1")
        );
    }

    #[test]
    fn quotes_and_comments_do_not_split_a_call() {
        assert_eq!(
            named("ariane claim 'acme/web#T004' # take it; now").as_deref(),
            Some("ariane claim 'acme/web#T004' --as agent:s1/a1 # take it; now")
        );
        assert_eq!(
            named("ariane next \"acme; web\" --claim").as_deref(),
            Some("ariane next \"acme; web\" --claim --as agent:s1/a1")
        );
    }

    #[test]
    fn wrappers_and_assignments_are_seen_through() {
        assert_eq!(
            named("ARIANE_REPO=~/c ariane claim T004").as_deref(),
            Some("ARIANE_REPO=~/c ariane claim T004 --as agent:s1/a1")
        );
        assert_eq!(
            named("rtk proxy ariane whoami").as_deref(),
            Some("rtk proxy ariane whoami --as agent:s1/a1")
        );
    }

    #[test]
    fn an_explicit_claimant_or_an_unreadable_line_is_kept() {
        assert_eq!(named("ariane claim T004 --as daedalus"), None);
        assert_eq!(named("ariane claim T004 --as=daedalus"), None);
        assert_eq!(named("ariane claim $(cat id)"), None);
        assert_eq!(named("ariane claim `cat id`"), None);
        assert_eq!(named("cat <<EOF\nariane claim T004\nEOF"), None);
    }

    #[test]
    fn the_hook_answer_keeps_the_other_fields_and_decides_no_permission() {
        let input =
            json!({ "command": "ariane claim T004", "description": "Claim", "timeout": 5000 });
        let answer = before("s1", Some("a1"), &input).unwrap();
        let output = &answer["hookSpecificOutput"];
        assert_eq!(output["hookEventName"], "PreToolUse");
        assert!(output.get("permissionDecision").is_none());
        assert_eq!(
            output["updatedInput"],
            json!({ "command": "ariane claim T004 --as agent:s1/a1", "description": "Claim", "timeout": 5000 })
        );
    }

    #[test]
    fn the_main_conversation_and_its_subagents_are_named_apart() {
        let input = json!({ "command": "ariane whoami" });
        let command = |agent: Option<&str>| {
            before("s1", agent, &input).unwrap()["hookSpecificOutput"]["updatedInput"]["command"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        assert_eq!(command(None), "ariane whoami --as agent:s1");
        assert_eq!(command(Some("a1")), "ariane whoami --as agent:s1/a1");
        assert_eq!(command(Some("a2")), "ariane whoami --as agent:s1/a2");
    }

    #[test]
    fn an_id_unfit_for_a_claim_changes_nothing() {
        let input = json!({ "command": "ariane whoami" });
        assert_eq!(before("s 1", None, &input), None);
        assert_eq!(before("s1", Some("a;rm"), &input), None);
        assert_eq!(before("", None, &input), None);
    }
}
