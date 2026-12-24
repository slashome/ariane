//! Who is calling: the claimant a command that names a holder writes in
//! `claimed_by` (ADR-0042 §1), and `ariane whoami`, which shows it.
//!
//! The claimant comes, in this order, from:
//!
//! 1. `--as <claimant>`, which the Claude Code `PreToolUse` hook adds to the
//!    commands that need it ([`crate::identify`]), with the session id and
//!    the subagent's id it alone receives;
//! 2. the `ARIANE_CLAIMANT` environment variable, for another harness or a
//!    script;
//! 3. the `owner` of `config.toml`, a person, when no agent is behind the
//!    command.
//!
//! A command run by Claude Code (`CLAUDE_CODE_SESSION_ID` set) that reaches
//! the third step is refused: the session id alone is shared by a
//! conversation and all its subagents, so writing `agent:<session>` could give
//! two subagents one claim, and writing the owner would hide that an agent
//! holds the task.

use std::fmt;
use std::process::ExitCode;

use anyhow::{Result, bail};
use serde_json::json;

use crate::cli::WhoamiArgs;

/// The environment variable another harness sets to name the agent.
pub const VARIABLE: &str = "ARIANE_CLAIMANT";

/// The environment variable Claude Code sets, in every Bash command, to its
/// session id.
pub const CLAUDE_SESSION: &str = "CLAUDE_CODE_SESSION_ID";

/// Who holds, or is about to hold, a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claimant {
    /// A person, by the handle declared under `[people]`.
    Person(String),
    /// An agent, by its session and, for a subagent, its own id.
    Agent {
        /// The session id of the conversation.
        session: String,
        /// The subagent's id; `None` for the main conversation.
        agent: Option<String>,
    },
}

impl Claimant {
    /// The agent `session`, or its subagent `agent`, when each part is a
    /// valid identifier (ADR-0042 §1).
    pub fn agent(session: &str, agent: Option<&str>) -> Option<Claimant> {
        let agent = agent.filter(|agent| !agent.is_empty());
        (is_part(session) && agent.is_none_or(is_part)).then(|| Claimant::Agent {
            session: session.to_owned(),
            agent: agent.map(str::to_owned),
        })
    }

    /// Reads `agent:<session>`, `agent:<session>/<agent>` or a handle.
    ///
    /// # Errors
    ///
    /// Fails on any other text.
    pub fn parse(text: &str) -> Result<Claimant> {
        let parsed = match text.strip_prefix("agent:") {
            Some(key) => match key.split_once('/') {
                Some((session, agent)) if !agent.is_empty() => {
                    Claimant::agent(session, Some(agent))
                }
                Some(_) => None,
                None => Claimant::agent(key, None),
            },
            None => crate::people::is_handle(text).then(|| Claimant::Person(text.to_owned())),
        };
        match parsed {
            Some(claimant) => Ok(claimant),
            None => bail!(
                "a claimant is `agent:<session>`, `agent:<session>/<agent>` (each part letters, digits, `.`, `_` or `-`) or a handle such as `daedalus`, not `{text}`"
            ),
        }
    }

    /// `"agent"` or `"person"`.
    pub fn kind(&self) -> &'static str {
        match self {
            Claimant::Person(_) => "person",
            Claimant::Agent { .. } => "agent",
        }
    }
}

impl fmt::Display for Claimant {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Claimant::Person(handle) => formatter.write_str(handle),
            Claimant::Agent { session, agent } => {
                write!(
                    formatter,
                    "agent:{}",
                    crate::focus::key(session, agent.as_deref())
                )
            }
        }
    }
}

/// Whether `part` is a session or agent id ADR-0042 accepts:
/// `^[A-Za-z0-9][A-Za-z0-9._-]*$`.
pub fn is_part(part: &str) -> bool {
    let mut chars = part.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// Where the claimant was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// `--as`, given by hand or added by the Claude Code hook.
    Flag,
    /// The `ARIANE_CLAIMANT` environment variable.
    Variable,
    /// The `owner` of `config.toml`.
    Owner,
}

impl Source {
    /// How `whoami` names it.
    pub fn name(self) -> &'static str {
        match self {
            Source::Flag => "as",
            Source::Variable => "variable",
            Source::Owner => "owner",
        }
    }

    fn describe(self) -> &'static str {
        match self {
            Source::Flag => "`--as`, given by hand or by the Claude Code hook",
            Source::Variable => "the `ARIANE_CLAIMANT` environment variable",
            Source::Owner => "the `owner` of config.toml",
        }
    }
}

/// What resolving the claimant reads, so that tests stand apart from the
/// process's environment and configuration.
#[derive(Debug, Default, Clone, Copy)]
pub struct Inputs<'a> {
    /// The value of `--as`.
    pub flag: Option<&'a str>,
    /// The value of `ARIANE_CLAIMANT`.
    pub variable: Option<&'a str>,
    /// The value of `CLAUDE_CODE_SESSION_ID`.
    pub claude_session: Option<&'a str>,
    /// The `owner` of `config.toml`.
    pub owner: Option<&'a str>,
}

fn given(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// Who is calling, from `inputs`, in the order of the module's doc. An empty
/// value counts as absent.
///
/// # Errors
///
/// Fails when the claimant given is malformed, when the command runs in a
/// Claude Code session that did not name its agent, or when nothing names a
/// claimant.
pub fn resolve(inputs: &Inputs) -> Result<(Claimant, Source)> {
    if let Some(flag) = given(inputs.flag) {
        return Ok((Claimant::parse(flag)?, Source::Flag));
    }
    if let Some(variable) = given(inputs.variable) {
        return Ok((Claimant::parse(variable)?, Source::Variable));
    }
    if given(inputs.claude_session).is_some() {
        bail!(
            "this command runs in a Claude Code session that did not name its agent: install the `PreToolUse` hook of adapters/claude/hooks.json, which adds `--as agent:<session>[/<agent>]`, or pass `--as` yourself. The session id alone is shared by a conversation and its subagents, so it cannot name one agent"
        );
    }
    match given(inputs.owner) {
        Some(owner) => Ok((Claimant::Person(owner.to_owned()), Source::Owner)),
        None => bail!(
            "no claimant: set `owner` in config.toml (`ariane config set owner <handle>`), pass `--as <handle>`, or set `ARIANE_CLAIMANT`"
        ),
    }
}

/// Who is calling this process: `flag`, then the environment, then the
/// machine's configuration.
///
/// # Errors
///
/// See [`resolve`]; also fails when `config.toml` cannot be read.
pub fn current(flag: Option<&str>) -> Result<(Claimant, Source)> {
    let variable = std::env::var(VARIABLE).ok();
    let claude_session = std::env::var(CLAUDE_SESSION).ok();
    let needs_owner = [flag, variable.as_deref(), claude_session.as_deref()]
        .iter()
        .all(|value| value.is_none_or(|value| value.trim().is_empty()));
    let owner = if needs_owner {
        crate::config::load(&crate::config::file())?.config.owner
    } else {
        None
    };
    resolve(&Inputs {
        flag,
        variable: variable.as_deref(),
        claude_session: claude_session.as_deref(),
        owner: owner.as_deref(),
    })
}

/// Runs `ariane whoami`.
///
/// # Errors
///
/// See [`current`].
pub fn run(flag: Option<&str>, args: &WhoamiArgs) -> Result<ExitCode> {
    let (claimant, source) = current(flag)?;
    if args.json {
        println!(
            "{}",
            json!({ "claimant": claimant.to_string(), "kind": claimant.kind(), "source": source.name() })
        );
    } else {
        println!(
            "{claimant}  ({}, from {})",
            claimant.kind(),
            source.describe()
        );
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(session: &str, agent: Option<&str>) -> Claimant {
        Claimant::agent(session, agent).unwrap()
    }

    #[test]
    fn the_flag_comes_before_the_variable_and_the_owner() {
        let inputs = Inputs {
            flag: Some("agent:s1/a1"),
            variable: Some("agent:s2"),
            claude_session: Some("s1"),
            owner: Some("daedalus"),
        };
        assert_eq!(
            resolve(&inputs).unwrap(),
            (agent("s1", Some("a1")), Source::Flag)
        );
    }

    #[test]
    fn the_variable_comes_before_the_owner() {
        let inputs = Inputs {
            variable: Some("agent:5d2e7b10"),
            owner: Some("daedalus"),
            ..Inputs::default()
        };
        assert_eq!(
            resolve(&inputs).unwrap(),
            (agent("5d2e7b10", None), Source::Variable)
        );
    }

    #[test]
    fn a_person_without_an_agent_is_the_owner() {
        let inputs = Inputs {
            owner: Some("daedalus"),
            ..Inputs::default()
        };
        assert_eq!(
            resolve(&inputs).unwrap(),
            (Claimant::Person("daedalus".to_owned()), Source::Owner)
        );
    }

    #[test]
    fn a_claude_code_session_that_named_no_agent_is_refused_rather_than_shared() {
        let inputs = Inputs {
            claude_session: Some("0b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9"),
            owner: Some("daedalus"),
            ..Inputs::default()
        };
        let error = resolve(&inputs).unwrap_err().to_string();
        assert!(error.contains("PreToolUse"), "{error}");
    }

    #[test]
    fn nothing_to_name_a_claimant_is_an_error() {
        let error = resolve(&Inputs {
            flag: Some(""),
            variable: Some(" "),
            ..Inputs::default()
        })
        .unwrap_err()
        .to_string();
        assert!(error.contains("owner"), "{error}");
    }

    #[test]
    fn two_subagents_of_one_session_are_two_claimants() {
        let first = agent("s1", Some("a1"));
        let second = agent("s1", Some("a2"));
        assert_ne!(first, second);
        assert_eq!(first.to_string(), "agent:s1/a1");
        assert_eq!(agent("s1", None).to_string(), "agent:s1");
        assert_ne!(agent("s1", None), first);
    }

    #[test]
    fn claimants_are_read_back_as_written() {
        for text in ["agent:s1", "agent:s1/agent-abc.1_x", "daedalus"] {
            assert_eq!(Claimant::parse(text).unwrap().to_string(), text);
        }
    }

    #[test]
    fn malformed_claimants_are_refused() {
        for text in [
            "agent:",
            "agent:s1/",
            "agent:s1/a/b",
            "agent:-s1",
            "agent:s 1",
            "Daedalus",
            "agent:s1;rm",
        ] {
            assert!(Claimant::parse(text).is_err(), "{text}");
        }
    }
}
