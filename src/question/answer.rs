//! Answers, or drops, a question, then offers to plan the tasks it leads to
//! (SPEC.md §1.3 "Asking and answering", ADR-0031).
//!
//! [`apply`] is the one piece of code that writes an answer: `ariane answer`
//! ([`run`]) builds its [`Request`] from [`AnswerArgs`], asking a terminal
//! for task titles when neither `--task` nor `--no-tasks` was given
//! ([`plan_tasks`]); `POST /api/questions/answer` builds the same `Request`
//! from its JSON body, where the titles are always named up front. Neither
//! caller duplicates the resolution of the answer, the write of the header
//! and body, or the planning of tasks.

use std::io::{BufRead, IsTerminal};
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use yaml_serde::{Mapping, Value};

use crate::cli::AnswerArgs;
use crate::closed;
use crate::item::{self, Document, Header, Kind};
use crate::node::{Category, Effective};
use crate::relations::Index;
use crate::schema;
use crate::show;
use crate::status::history::{self, Mark};
use crate::tree::{self, NodePath, Tree};

/// The answer given to a question, however it was given: an existing
/// option's id, free text, a new option added then chosen, or none at all.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Given {
    /// The id of an option already offered.
    Option { id: String },
    /// Free text, for a question without options.
    Text { text: String },
    /// A new option, added to `options` then chosen.
    Other { id: String, label: String },
    /// No answer: the question is dropped.
    Drop,
}

/// What [`apply`] needs to answer a question, besides the question itself:
/// the body of `POST /api/questions/answer`, and what [`run`] builds from
/// [`AnswerArgs`].
#[derive(Debug, Clone, Deserialize)]
pub struct Request {
    pub given: Given,
    #[serde(default)]
    pub reason: Option<String>,
    /// Items the answer produced besides the tasks planned here, as
    /// `<node>#<id>` or a bare id.
    #[serde(default)]
    pub outcome: Vec<String>,
    /// Titles of the tasks to plan from the answer; empty plans none.
    #[serde(default)]
    pub tasks: Vec<String>,
}

/// One task [`apply`] created from the answer.
#[derive(Debug, Clone, Serialize)]
pub struct Created {
    pub id: String,
    pub title: String,
}

/// What answering, or dropping, a question produced.
#[derive(Debug)]
pub struct Answered {
    /// The question's reference, as shown.
    pub reference: String,
    /// The file written, to find the question again once the tree reloads.
    pub file: PathBuf,
    pub status: &'static str,
    pub created: Vec<Created>,
}

/// Why [`apply`] refused to answer, each variant mapping to one HTTP status
/// of `POST /api/questions/answer`.
#[derive(Debug)]
pub enum Refusal {
    /// The reference names no item, or several: `404`.
    NotFound(String),
    /// The reference is not a question, it is not `open`, or the answer
    /// given does not fit its options: `422`.
    Invalid(String),
    /// The file could not be read or written: `500`.
    Failed(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::NotFound(message) | Refusal::Invalid(message) | Refusal::Failed(message) => {
                f.write_str(message)
            }
        }
    }
}

/// The id chosen and, when it names a new option, the entry to add to
/// `options` first.
struct Answer {
    id_or_text: String,
    added_option: Option<Mapping>,
}

/// Resolves `given` against `options`, the question's current ones.
///
/// # Errors
///
/// Returns [`Refusal::Invalid`] when an option id is unknown, free text is
/// given although the question has options, or a new option's id is
/// malformed or already one of `options`.
fn resolve(
    given: &Given,
    reference: &str,
    options: &[(String, String)],
) -> Result<Answer, Refusal> {
    match given {
        Given::Option { id } => {
            if !options.iter().any(|(existing, _)| existing == id) {
                return Err(Refusal::Invalid(format!(
                    "`{id}` names no option of {reference}"
                )));
            }
            Ok(Answer {
                id_or_text: id.clone(),
                added_option: None,
            })
        }
        Given::Text { text } => {
            if !options.is_empty() {
                return Err(Refusal::Invalid(format!(
                    "{reference} has options: give one, or a new one, instead of free text"
                )));
            }
            Ok(Answer {
                id_or_text: text.clone(),
                added_option: None,
            })
        }
        Given::Other { id, label } => {
            if id.is_empty() || label.is_empty() {
                return Err(Refusal::Invalid(
                    "an added option needs an id and a label".to_owned(),
                ));
            }
            if !schema::is_option_id(id) {
                return Err(Refusal::Invalid(format!(
                    "`{id}` does not match ^[a-z][a-z0-9-]*$"
                )));
            }
            if options.iter().any(|(existing, _)| existing == id) {
                return Err(Refusal::Invalid(format!(
                    "`{id}` is already an option of {reference}"
                )));
            }
            let mut entry = Mapping::new();
            entry.insert(Value::String("id".to_owned()), Value::String(id.clone()));
            entry.insert(
                Value::String("label".to_owned()),
                Value::String(label.clone()),
            );
            Ok(Answer {
                id_or_text: id.clone(),
                added_option: Some(entry),
            })
        }
        Given::Drop => unreachable!("apply handles Given::Drop before resolving an answer"),
    }
}

/// Answers, or drops, the question `reference` names, then plans one task
/// per title of `request.tasks`: the core of `ariane answer` and
/// `POST /api/questions/answer` (ADR-0031).
///
/// # Errors
///
/// Returns a [`Refusal`] and writes nothing when the reference names no
/// question, the question is not `open`, the answer given is refused (see
/// [`resolve`]), or a file cannot be read or written.
pub fn apply(
    tree: &Tree,
    reference: &str,
    request: &Request,
    here: Option<&NodePath>,
) -> Result<Answered, Refusal> {
    let item = show::find(tree, reference, here)
        .map_err(|failure| Refusal::NotFound(format!("{failure:#}")))?;
    if item.kind != Kind::Question {
        return Err(Refusal::Invalid(format!(
            "{} is not a question",
            item.reference().unwrap_or_else(|| reference.to_owned())
        )));
    }
    let shown = item.reference().unwrap_or_else(|| reference.to_owned());
    let status = item.document.text("status");
    if status != Some("open") {
        return Err(Refusal::Invalid(format!(
            "{shown} is `{}`, not open: it was already answered or dropped",
            status.unwrap_or("?")
        )));
    }
    let text = std::fs::read_to_string(&item.file).map_err(|failure| {
        Refusal::Failed(format!("reading {}: {failure}", item.file.display()))
    })?;
    let document = Document::parse(&text);
    let Header::Present(mut header) = document.header else {
        return Err(Refusal::Invalid(format!(
            "{} has no readable front-matter",
            item.file.display()
        )));
    };
    let options: Vec<(String, String)> = header
        .get("options")
        .and_then(Value::as_sequence)
        .map(|entries| {
            entries
                .iter()
                .filter_map(|entry| {
                    let entry = entry.as_mapping()?;
                    Some((
                        entry.get("id")?.as_str()?.to_owned(),
                        entry.get("label")?.as_str()?.to_owned(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();

    let mark = Mark::of(&header, item.kind);
    let dropped = matches!(request.given, Given::Drop);
    let mut outcome: Vec<String> = Vec::new();
    if dropped {
        item::set_key(
            &mut header,
            "status",
            Some(Value::String("dropped".to_owned())),
        );
    } else {
        let answer = resolve(&request.given, &shown, &options)?;
        if let Some(added) = answer.added_option {
            let mut sequence = header
                .get("options")
                .and_then(Value::as_sequence)
                .cloned()
                .unwrap_or_default();
            sequence.push(Value::Mapping(added));
            item::set_key(&mut header, "options", Some(Value::Sequence(sequence)));
        }
        item::set_key(
            &mut header,
            "status",
            Some(Value::String("answered".to_owned())),
        );
        item::set_key(
            &mut header,
            "answer",
            Some(Value::String(answer.id_or_text)),
        );
        item::set_key(
            &mut header,
            "answered",
            Some(Value::String(closed::today())),
        );
        outcome.extend(request.outcome.iter().cloned());
    }
    history::record(&mut header, item.kind, &mark, &history::now());

    let mut body = document.body.clone();
    if let Some(reason) = &request.reason
        && !reason.trim().is_empty()
    {
        if !body.is_empty() && !body.ends_with('\n') {
            body.push('\n');
        }
        if !body.is_empty() {
            body.push('\n');
        }
        body.push_str("## Réponse\n\n");
        body.push_str(reason.trim());
        body.push('\n');
    }

    let planned = if dropped {
        &[][..]
    } else {
        request.tasks.as_slice()
    };
    let mut created = Vec::new();
    if !planned.is_empty() {
        let effective = tree.configs.effective(&item.node);
        let parent = parent_story(tree, item, &header);
        let question_id = item.id().unwrap_or_default();
        created = create_tasks(
            tree,
            item,
            question_id,
            &effective,
            parent.as_deref(),
            planned,
        )
        .map_err(|failure| Refusal::Failed(format!("{failure:#}")))?;
        outcome.extend(created.iter().map(|task| task.id.clone()));
    }
    if !outcome.is_empty() {
        item::set_key(
            &mut header,
            "outcome",
            Some(Value::Sequence(
                outcome.into_iter().map(Value::String).collect(),
            )),
        );
    }

    let rendered =
        item::render(&header, &body).map_err(|failure| Refusal::Failed(format!("{failure:#}")))?;
    std::fs::write(&item.file, rendered).map_err(|failure| {
        Refusal::Failed(format!("writing {}: {failure}", item.file.display()))
    })?;

    Ok(Answered {
        reference: shown,
        file: item.file.clone(),
        status: if dropped { "dropped" } else { "answered" },
        created,
    })
}

/// Builds the [`Given`] of `args`: clap's `given` argument group guarantees
/// exactly one of `option`, `text`, `other` and `drop` is set.
///
/// # Errors
///
/// Fails when `--other` is not `id=label`.
fn given_from_args(args: &AnswerArgs) -> Result<Given> {
    if args.drop {
        return Ok(Given::Drop);
    }
    if let Some(option) = &args.option {
        return Ok(Given::Option { id: option.clone() });
    }
    if let Some(text) = &args.text {
        return Ok(Given::Text { text: text.clone() });
    }
    if let Some(other) = &args.other {
        let Some((id, label)) = other.split_once('=') else {
            bail!("`--other {other}` must be `id=label`");
        };
        if id.is_empty() || label.is_empty() {
            bail!("`--other {other}` must be `id=label`");
        }
        return Ok(Given::Other {
            id: id.to_owned(),
            label: label.to_owned(),
        });
    }
    bail!("give an option id, --text, --other or --drop, exactly one");
}

/// Runs `ariane answer`: builds a [`Request`] from `args`, asking a terminal
/// for task titles when neither `--task` nor `--no-tasks` was given, then
/// calls [`apply`].
///
/// # Errors
///
/// Fails when the reference is not a question, the question is not `open`,
/// the answer given is refused (see [`resolve`]), standard input cannot be
/// read, or a file cannot be read or written.
pub fn run(tree: &Tree, args: &AnswerArgs, here: Option<&NodePath>) -> Result<ExitCode> {
    let given = given_from_args(args)?;
    let tasks = plan_tasks(args)?;
    let request = Request {
        given,
        reason: args.reason.clone(),
        outcome: args.outcome.clone(),
        tasks,
    };
    let answered =
        apply(tree, &args.reference, &request, here).map_err(|refusal| anyhow!("{refusal}"))?;

    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "reference": answered.reference,
                "status": answered.status,
            }))?
        );
    } else if answered.status == "dropped" {
        println!("{} dropped", answered.reference);
    } else {
        println!("{} answered", answered.reference);
    }
    Ok(ExitCode::SUCCESS)
}

/// The question's `parent`, when it resolves to a story: the tasks planned
/// from the answer are created under it (ADR-0031).
fn parent_story(tree: &Tree, item: &tree::Item, header: &Mapping) -> Option<String> {
    let raw = header.get("parent")?.as_str()?;
    let index = Index::new(tree);
    let target = index
        .resolve(raw, &item.node)
        .filter(|target| target.kind == Kind::Story)?;
    super::short_reference(target, &item.node)
}

/// The titles of the tasks to plan: `--task` (repeated) without asking,
/// nothing with `--no-tasks`, otherwise an interactive prompt on a terminal,
/// and nothing at all off one (an agent asks through its own questionnaire
/// first, then passes `--task` or `--no-tasks`).
///
/// # Errors
///
/// Fails only if reading the prompt's answers from standard input fails.
fn plan_tasks(args: &AnswerArgs) -> Result<Vec<String>> {
    if args.no_tasks {
        return Ok(Vec::new());
    }
    if !args.task.is_empty() {
        return Ok(args.task.clone());
    }
    if !std::io::stdin().is_terminal() {
        return Ok(Vec::new());
    }
    prompt_for_tasks()
}

/// Asks « Créer des tâches à partir de cette réponse ? », then one title per
/// line until a blank one, on standard error so the titles alone could be
/// piped from standard input.
fn prompt_for_tasks() -> Result<Vec<String>> {
    eprint!("Créer des tâches à partir de cette réponse ? [y/N] ");
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    if !matches!(
        line.trim().to_lowercase().as_str(),
        "y" | "yes" | "o" | "oui"
    ) {
        return Ok(Vec::new());
    }
    let mut titles = Vec::new();
    loop {
        eprint!("Titre de la tâche (vide pour arrêter) : ");
        let mut title = String::new();
        if std::io::stdin().lock().read_line(&mut title)? == 0 {
            break;
        }
        let title = title.trim();
        if title.is_empty() {
            break;
        }
        titles.push(title.to_owned());
    }
    Ok(titles)
}

/// The status a newly created task takes: the first of the node's effective
/// workflow whose category is `backlog`, else its first status at all.
fn initial_status(effective: &Effective) -> String {
    effective
        .workflow
        .iter()
        .find(|status| status.category == Category::Backlog)
        .or_else(|| effective.workflow.first())
        .map_or_else(|| "backlog".to_owned(), |status| status.id.clone())
}

/// Creates one task per title of `titles`, in `item`'s node, under `parent`
/// when given, each naming the question's bare `question_id` in its `refs`
/// (both always share `item`'s node); returns what was created, to list in
/// the question's `outcome` and to show in the interface (ADR-0031).
///
/// # Errors
///
/// Fails when a file cannot be written.
fn create_tasks(
    tree: &Tree,
    item: &tree::Item,
    question_id: &str,
    effective: &Effective,
    parent: Option<&str>,
    titles: &[String],
) -> Result<Vec<Created>> {
    let ids = super::next_ids(tree, &item.node, Kind::Task, titles.len());
    let status = initial_status(effective);
    let mut created = Vec::new();
    for (id, title) in ids.iter().zip(titles) {
        let entries = vec![
            ("ariane", Some(Value::from(item::SCHEMA_VERSION))),
            ("node", Some(Value::String(item.node.as_str().to_owned()))),
            ("id", Some(Value::String(id.clone()))),
            ("title", Some(Value::String(title.clone()))),
            ("status", Some(Value::String(status.clone()))),
            (
                "parent",
                parent.map(|parent| Value::String(parent.to_owned())),
            ),
            ("created", Some(Value::String(closed::today()))),
            (
                "refs",
                Some(Value::Sequence(vec![Value::String(question_id.to_owned())])),
            ),
        ];
        let header = super::header(entries);
        super::write_new_item(tree, &item.node, Kind::Task, id, title, header)?;
        created.push(Created {
            id: id.clone(),
            title: title.clone(),
        });
    }
    Ok(created)
}
