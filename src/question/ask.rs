//! `ariane ask`: creates a question (SPEC.md §1.3 "Asking and answering",
//! ADR-0031).

use std::collections::HashSet;
use std::process::ExitCode;

use anyhow::{Result, bail};
use yaml_serde::Value;

use crate::cli::AskArgs;
use crate::closed;
use crate::item::{self, Kind};
use crate::relations::Index;
use crate::schema;
use crate::tree::{NodePath, Tree};

/// One `--option id=label[:summary]`, parsed.
struct RawOption<'a> {
    id: &'a str,
    label: &'a str,
    summary: Option<&'a str>,
}

/// Parses `--option id=label[:summary]`.
///
/// # Errors
///
/// Fails when it does not match that shape, or `id` or `label` is empty.
fn parse_option(raw: &str) -> Result<RawOption<'_>> {
    let Some((id, rest)) = raw.split_once('=') else {
        bail!("`--option {raw}` must be `id=label` or `id=label:summary`");
    };
    let (label, summary) = match rest.split_once(':') {
        Some((label, summary)) => (label, Some(summary)),
        None => (rest, None),
    };
    if id.is_empty() || label.is_empty() {
        bail!("`--option {raw}` must be `id=label` or `id=label:summary`");
    }
    Ok(RawOption { id, label, summary })
}

/// Runs `ariane ask`: creates a question with its options, its
/// recommendation and what it blocks.
///
/// # Errors
///
/// Fails when the node does not exist, a `--to` or `--by` handle is not
/// declared under `[people]` (`agent` excepted for `--by`), an `--option` is
/// malformed or its id is repeated, `--recommend` names no option, a
/// `--blocks` or `--parent` reference does not resolve, or the file cannot
/// be written.
pub fn run(tree: &Tree, args: &AskArgs) -> Result<ExitCode> {
    let node = NodePath::new(&args.node);
    if !tree.node_dir(&node).is_dir() {
        bail!("`{node}` is not a node");
    }
    if args.to.is_empty() {
        bail!("ask at least one person with --to");
    }
    let effective = tree.configs.effective(&node);
    for handle in &args.to {
        if !effective.people.contains_key(handle) {
            bail!("`--to {handle}` is no one declared under [people] of `{node}` or an ancestor");
        }
    }
    if let Some(by) = &args.by
        && by != "agent"
        && !effective.people.contains_key(by)
    {
        bail!(
            "`--by {by}` is no one declared under [people] of `{node}` or an ancestor, and is not `agent`"
        );
    }
    let mut seen = HashSet::new();
    let mut options = Vec::new();
    for raw in &args.option {
        let parsed = parse_option(raw)?;
        if !schema::is_option_id(parsed.id) {
            bail!(
                "`--option {raw}`: `{}` does not match ^[a-z][a-z0-9-]*$",
                parsed.id
            );
        }
        if !seen.insert(parsed.id) {
            bail!("`--option {raw}`: id `{}` is already used", parsed.id);
        }
        options.push(parsed);
    }
    if let Some(recommended) = &args.recommend
        && !options.iter().any(|option| option.id == recommended)
    {
        bail!("`--recommend {recommended}` names no `--option`");
    }
    let index = Index::new(tree);
    let parent = match &args.parent {
        Some(raw) => {
            let Some(target) = index.resolve(raw, &node) else {
                bail!("`--parent {raw}` points to no existing item");
            };
            if !matches!(target.kind, Kind::Story | Kind::Epic) {
                bail!("`--parent {raw}` must be a story or an epic");
            }
            crate::create::short_reference(target, &node)
        }
        None => None,
    };
    let mut blocked = Vec::new();
    for raw in &args.blocks {
        let Some(item) = index.resolve(raw, &node) else {
            bail!("`--blocks {raw}` points to no existing item");
        };
        blocked.push(item.file.clone());
    }

    let id = crate::create::next_id(tree, &node, Kind::Question);
    let options_value = (!options.is_empty()).then(|| {
        Value::Sequence(
            options
                .iter()
                .map(|option| {
                    let mut entry = yaml_serde::Mapping::new();
                    entry.insert(
                        Value::String("id".to_owned()),
                        Value::String(option.id.to_owned()),
                    );
                    entry.insert(
                        Value::String("label".to_owned()),
                        Value::String(option.label.to_owned()),
                    );
                    if let Some(summary) = option.summary {
                        entry.insert(
                            Value::String("summary".to_owned()),
                            Value::String(summary.to_owned()),
                        );
                    }
                    Value::Mapping(entry)
                })
                .collect(),
        )
    });
    let entries = vec![
        ("ariane", Some(Value::from(item::SCHEMA_VERSION))),
        ("node", Some(Value::String(node.as_str().to_owned()))),
        ("id", Some(Value::String(id.clone()))),
        ("title", Some(Value::String(args.title.clone()))),
        ("status", Some(Value::String("open".to_owned()))),
        ("parent", parent.map(Value::String)),
        (
            "asked_to",
            Some(Value::Sequence(
                args.to.iter().cloned().map(Value::String).collect(),
            )),
        ),
        ("asked_by", args.by.clone().map(Value::String)),
        ("options", options_value),
        ("recommended", args.recommend.clone().map(Value::String)),
        ("created", Some(Value::String(closed::today()))),
    ];
    let header = crate::create::header(entries);
    crate::create::write_new_item(tree, &node, Kind::Question, &id, &args.title, header)?;

    let reference = crate::tree::full_reference(&node, &id);
    for file in &blocked {
        super::add_depends_on(file, &reference)?;
    }

    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({ "reference": reference }))?
        );
    } else {
        println!("{reference} created, asked to {}", args.to.join(", "));
        if !blocked.is_empty() {
            println!("added to the depends_on of {}", args.blocks.join(", "));
        }
    }
    Ok(ExitCode::SUCCESS)
}
