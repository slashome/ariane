//! A node's own settings: its `description` and its `[features]`, how
//! `ariane node` and `PATCH /api/nodes` read and write them (SPEC.md §1.5
//! "Changing a node", ADR-0035, ADR-0036).
//!
//! [`report`] gives a node's description, the value of each feature with the
//! node it comes from, and where the rest of what it inherits comes from: its
//! workflow, release list, tracker, estimates, people, rights, roles and
//! personas. [`change`]
//! writes the description and features of the node's own `node.toml` through
//! [`crate::node::edit`], comments, order and the other tables kept; a feature
//! set to `None` is removed, so that it is inherited again.

use std::collections::BTreeMap;
use std::io::Read as _;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use toml_edit::{DocumentMut, Item as TomlItem, Table, Value as TomlValue};

use super::features::{Feature, Features, origin};
use super::{FILE as NODE_FILE, set_text, set_value};
use crate::cli::{NodeArgs, NodeCommand};
use crate::estimate::declare::{Sources as EstimateSources, sources as estimate_sources};
use crate::tree::{NodePath, Tree};

/// What a node declares and inherits: `ariane node <node> --json` and the
/// answer of `PATCH /api/nodes`.
#[derive(Debug, Clone)]
pub struct Report {
    /// The node.
    pub node: NodePath,
    /// Its own description, never inherited.
    pub description: Option<String>,
    /// Its features and the node each comes from.
    pub features: Features,
    /// The node its workflow comes from; `None` for the default workflow.
    pub workflow_from: Option<NodePath>,
    /// The node its release list comes from; `None` when no list applies.
    pub releases_from: Option<NodePath>,
    /// The node its tracker binding comes from.
    pub tracker_from: Option<NodePath>,
    /// The node each key of its estimates comes from.
    pub estimates_from: EstimateSources,
    /// The node each person comes from, by handle.
    pub people_from: BTreeMap<String, NodePath>,
    /// The node each right comes from, by id; empty where roles are off.
    pub rights_from: BTreeMap<String, NodePath>,
    /// The node each role comes from, by id; empty where roles are off.
    pub roles_from: BTreeMap<String, NodePath>,
    /// The node each persona comes from, by id; empty where personas are off.
    pub personas_from: BTreeMap<String, NodePath>,
}

impl Report {
    /// The report as JSON: `node`, `description`, `features`, `features_from`
    /// and `inherited`, which says where the rest comes from.
    pub fn json(&self) -> Value {
        json!({
            "node": self.node,
            "description": self.description,
            "features": self.features.values(),
            "features_from": self.features.sources(),
            "inherited": {
                "workflow_from": self.workflow_from,
                "releases_from": self.releases_from,
                "tracker_from": self.tracker_from,
                "estimates_from": self.estimates_from,
                "people_from": self.people_from,
                "rights_from": self.rights_from,
                "roles_from": self.roles_from,
                "personas_from": self.personas_from,
            },
        })
    }
}

/// What `node` declares and inherits.
pub fn report(tree: &Tree, node: &NodePath) -> Report {
    let effective = tree.configs.effective(node);
    Report {
        node: node.clone(),
        description: tree.configs.description(node).map(str::to_owned),
        features: effective.features,
        workflow_from: effective.workflow_from,
        releases_from: effective.releases_from,
        tracker_from: effective.tracker_from,
        estimates_from: estimate_sources(&tree.configs, node),
        people_from: effective.people_from,
        rights_from: effective.rights_from,
        roles_from: effective.roles_from,
        personas_from: effective.personas_from,
    }
}

/// A change of a node's own settings; an absent part is left as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Change {
    /// The new description, `Some(None)` to remove it.
    pub description: Option<Option<String>>,
    /// Each feature to set, `None` to remove it so that it is inherited.
    pub features: Vec<(Feature, Option<bool>)>,
}

impl Change {
    /// Whether the change changes nothing.
    pub fn is_empty(&self) -> bool {
        self.description.is_none() && self.features.is_empty()
    }
}

/// Reads `<key>=on|off|inherit`, as `--feature` takes it.
///
/// # Errors
///
/// Refuses an unknown key and a value other than `on`, `off`, `inherit`.
pub fn parse_feature(text: &str) -> Result<(Feature, Option<bool>), String> {
    let Some((key, value)) = text.split_once('=') else {
        return Err(format!(
            "`{text}` is not `<feature>=on|off|inherit`, such as `stories.personas=on`"
        ));
    };
    let feature = feature(key)?;
    let value = match value.trim() {
        "on" | "true" => Some(true),
        "off" | "false" => Some(false),
        "inherit" => None,
        other => {
            return Err(format!(
                "`{other}` is not a value of a feature: on, off or inherit"
            ));
        }
    };
    Ok((feature, value))
}

/// The feature whose key is `key`, or the refusal that lists them.
///
/// # Errors
///
/// Refuses a key that names no feature.
pub fn feature(key: &str) -> Result<Feature, String> {
    Feature::from_id(key).ok_or_else(|| {
        let keys: Vec<&str> = Feature::ALL.iter().map(|feature| feature.id()).collect();
        format!("`{}` is not a feature: {}", key.trim(), keys.join(", "))
    })
}

/// Writes `change` into `node`'s own `node.toml`, all of it or nothing.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown node
/// and an empty change.
pub fn change(tree: &Tree, node: &NodePath, change: &Change) -> Result<Result<(), String>> {
    if !tree.node_dir(node).is_dir() {
        return Ok(Err(format!("`{node}` is not a node")));
    }
    if change.is_empty() {
        return Ok(Err(
            "nothing to change: give a description or a feature".to_owned()
        ));
    }
    crate::node::edit(&tree.node_dir(node).join(NODE_FILE), |document| {
        if let Some(description) = &change.description {
            write_description(document, description.as_deref());
        }
        for (feature, value) in &change.features {
            write_feature(document, *feature, *value)?;
        }
        Ok(())
    })
}

/// `text`, a `node.toml`, with `feature` set to `value`, the rest of the
/// file kept; `ariane migrate` writes `stories.personas` this way.
///
/// # Errors
///
/// Refuses a text that is not TOML, or whose `[features]` is not a table.
pub fn with_feature(text: &str, feature: Feature, value: bool) -> Result<String, String> {
    let mut document: DocumentMut = text.parse().map_err(|error| format!("{error}"))?;
    write_feature(&mut document, feature, Some(value))?;
    Ok(document.to_string())
}

/// Sets the top-level `description`; an empty or absent one removes the key.
fn write_description(document: &mut DocumentMut, description: Option<&str>) {
    set_text(document.as_table_mut(), "description", description);
}

/// The `[features]` table of `document`, created implicit when absent.
fn features_table(document: &mut DocumentMut) -> Result<&mut Table, String> {
    if !document.contains_key("features") {
        let mut table = Table::new();
        table.set_implicit(true);
        document.insert("features", TomlItem::Table(table));
    }
    document
        .get_mut("features")
        .and_then(TomlItem::as_table_mut)
        .ok_or_else(|| "`features` of this node.toml is not a table".to_owned())
}

/// Sets or removes one feature, `[features]` and `[features.stories]`
/// created when needed and removed once empty.
fn write_feature(
    document: &mut DocumentMut,
    feature: Feature,
    value: Option<bool>,
) -> Result<(), String> {
    let table = features_table(document)?;
    match feature {
        Feature::Stories | Feature::StoriesRoles | Feature::StoriesPersonas => {
            write_stories(table, feature, value)?;
        }
        _ => match value {
            Some(value) => set_value(table, feature.id(), TomlValue::from(value)),
            None => {
                table.remove(feature.id());
            }
        },
    }
    if table.is_empty() {
        document.remove("features");
    }
    Ok(())
}

/// Sets or removes `stories`, `stories.roles` or `stories.personas`:
/// `stories` stays a boolean while it is alone, and becomes a
/// `[features.stories]` table, its value moved to `enabled`, once `roles` or
/// `personas` is set beside it.
fn write_stories(
    features: &mut Table,
    feature: Feature,
    value: Option<bool>,
) -> Result<(), String> {
    let key = feature.stories_key().unwrap_or("enabled");
    if let Some(enabled) = features.get("stories").and_then(TomlItem::as_bool) {
        if feature == Feature::Stories {
            match value {
                Some(value) => set_value(features, "stories", TomlValue::from(value)),
                None => {
                    features.remove("stories");
                }
            }
            return Ok(());
        }
        let Some(value) = value else {
            return Ok(());
        };
        let mut table = Table::new();
        table.insert("enabled", toml_edit::value(enabled));
        table.insert(key, toml_edit::value(value));
        features.insert("stories", TomlItem::Table(table));
        return Ok(());
    }
    if !features.contains_key("stories") {
        let Some(value) = value else {
            return Ok(());
        };
        if feature == Feature::Stories {
            features.insert("stories", toml_edit::value(value));
        } else {
            let mut table = Table::new();
            table.insert(key, toml_edit::value(value));
            features.insert("stories", TomlItem::Table(table));
        }
        return Ok(());
    }
    let stories = features
        .get_mut("stories")
        .and_then(TomlItem::as_table_like_mut)
        .ok_or_else(|| {
            "`features.stories` of this node.toml is neither a boolean nor a table".to_owned()
        })?;
    match value {
        Some(value) => set_value(stories, key, TomlValue::from(value)),
        None => {
            stories.remove(key);
        }
    }
    let empty = stories.is_empty();
    if empty {
        features.remove("stories");
    }
    Ok(())
}

/// Runs `ariane node`: prints a node's settings, or changes its own
/// description and features first.
///
/// # Errors
///
/// Fails when a file cannot be read or written, and when a change is refused.
pub fn run(tree: &Tree, args: &NodeArgs, here: Option<&NodePath>) -> Result<ExitCode> {
    let (node, json, outcome) = match &args.command {
        Some(NodeCommand::Set {
            node,
            description,
            no_description,
            features,
            json,
        }) => {
            let node = NodePath::new(node);
            let mut wanted = Change::default();
            if *no_description {
                wanted.description = Some(None);
            }
            if let Some(description) = description {
                wanted.description = Some(Some(read_description(description)?));
            }
            for text in features {
                match parse_feature(text) {
                    Ok(feature) => wanted.features.push(feature),
                    Err(refusal) => bail!("{refusal}"),
                }
            }
            let outcome = change(tree, &node, &wanted)?;
            (node, *json, Some(outcome))
        }
        None => {
            let node = args
                .node
                .as_deref()
                .map(NodePath::new)
                .or_else(|| here.cloned())
                .unwrap_or_default();
            (node, args.json, None)
        }
    };
    if let Some(Err(refusal)) = outcome {
        bail!("{refusal}");
    }
    let tree = match outcome {
        Some(_) => &Tree::load(&tree.root)?,
        None => tree,
    };
    if !tree.node_dir(&node).is_dir() {
        bail!("`{node}` is not a node");
    }
    let report = report(tree, &node);
    if json {
        println!("{}", serde_json::to_string_pretty(&report.json())?);
    } else {
        print!("{}", describe(&report));
    }
    Ok(ExitCode::SUCCESS)
}

/// The description `--description` gives: its text, or standard input for `-`.
fn read_description(text: &str) -> Result<String> {
    if text != "-" {
        return Ok(text.to_owned());
    }
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .context("reading the description from standard input")?;
    Ok(input)
}

/// The lines `ariane node <node>` prints: the first line of its description,
/// each feature with its value and origin, then where the rest comes from.
fn describe(report: &Report) -> String {
    let node = &report.node;
    let shown = if node.is_home() {
        "(home)".to_owned()
    } else {
        node.to_string()
    };
    let mut text = format!("{shown}\n");
    let summary = report
        .description
        .as_deref()
        .and_then(|description| description.lines().find(|line| !line.trim().is_empty()))
        .unwrap_or("(none)");
    text.push_str(&format!("  description  {summary}\n"));
    text.push_str("  features\n");
    for feature in Feature::ALL {
        let value = if report.features.value(feature) {
            "on"
        } else {
            "off"
        };
        let mut origin = origin(node, report.features.source(feature));
        if report.features.value(feature) && !report.features.is_on(feature) {
            let off = match report.features.deciding_off(feature) {
                Feature::Stories => "stories are off".to_owned(),
                other => format!("{} is off", other.id()),
            };
            origin.push_str(&format!(", but {off}"));
        }
        text.push_str(&format!("    {:<17} {value:<4} {origin}\n", feature.id()));
    }
    text.push_str("  inherits\n");
    let single = |label: &str, source: Option<&NodePath>, none: &str| {
        let shown = match source {
            Some(_) => origin(node, source),
            None => none.to_owned(),
        };
        format!("    {label:<17} {shown}\n")
    };
    text.push_str(&single(
        "workflow",
        report.workflow_from.as_ref(),
        "default",
    ));
    text.push_str(&single("releases", report.releases_from.as_ref(), "none"));
    text.push_str(&single("tracker", report.tracker_from.as_ref(), "none"));
    text.push_str(&format!(
        "    {:<17} {}\n",
        "people",
        count_by_origin(node, report.people_from.values())
    ));
    if report.features.is_on(Feature::StoriesRoles) {
        text.push_str(&format!(
            "    {:<17} {}\n",
            "rights",
            count_by_origin(node, report.rights_from.values())
        ));
        text.push_str(&format!(
            "    {:<17} {}\n",
            "roles",
            count_by_origin(node, report.roles_from.values())
        ));
    }
    if report.features.is_on(Feature::StoriesPersonas) {
        text.push_str(&format!(
            "    {:<17} {}\n",
            "personas",
            count_by_origin(node, report.personas_from.values())
        ));
    }
    text
}

/// How many entries come from each node, `none` for none: `2 own, 5 from hermes`.
fn count_by_origin<'a>(node: &NodePath, sources: impl Iterator<Item = &'a NodePath>) -> String {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for source in sources {
        *counts.entry(origin(node, Some(source))).or_default() += 1;
    }
    if counts.is_empty() {
        return "none".to_owned();
    }
    counts
        .into_iter()
        .map(|(origin, count)| format!("{count} {origin}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Unit tests of the node settings writer.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;
    use toml_edit::TableLike;

    /// The keys of `table`, in order.
    fn keys(table: &dyn TableLike) -> Vec<String> {
        table.iter().map(|(key, _)| key.to_owned()).collect()
    }

    /// A node `p` with a commented `node.toml`, and its child `p/c` without one.
    fn sample() -> (Repo, Tree) {
        let repo = Repo::new();
        repo.write(
            "p/node.toml",
            "# p\ndescription = \"p\"\n\n[features]\nepics = false # no epics here\n\n[[release]]\nname = \"1.0\"\n",
        )
        .write("p/c/tasks/t.md", "# t\n");
        let tree = Tree::load(repo.root()).unwrap();
        (repo, tree)
    }

    /// The `node.toml` of `node`.
    fn read(repo: &Repo, node: &str) -> String {
        std::fs::read_to_string(repo.root().join("tree").join(node).join("node.toml"))
            .unwrap_or_default()
    }

    /// Sets the features `texts`, as `--feature` takes them, on `node`.
    fn set(tree: &Tree, node: &str, texts: &[&str]) -> Result<(), String> {
        let features = texts
            .iter()
            .map(|text| parse_feature(text))
            .collect::<Result<Vec<_>, _>>()?;
        change(
            tree,
            &NodePath::new(node),
            &Change {
                description: None,
                features,
            },
        )
        .unwrap()
    }

    #[test]
    fn a_feature_is_set_in_place_keeping_its_comment_and_the_rest_of_the_file() {
        let (repo, tree) = sample();
        let before = read(&repo, "p");
        set(&tree, "p", &["epics=on"]).unwrap();
        assert_eq!(
            read(&repo, "p"),
            before.replace("epics = false #", "epics = true #")
        );
        set(&tree, "p", &["epics=inherit"]).unwrap();
        assert_eq!(
            read(&repo, "p"),
            "# p\ndescription = \"p\"\n\n[[release]]\nname = \"1.0\"\n"
        );
    }

    #[test]
    fn a_child_gets_its_own_key_and_inherits_the_others() {
        let (repo, tree) = sample();
        set(
            &tree,
            "p/c",
            &["stories.roles=on", "stories.personas=on", "reflexions=off"],
        )
        .unwrap();
        let written = read(&repo, "p/c");
        let parsed: crate::node::NodeFile = toml::from_str(&written).unwrap();
        assert_eq!(parsed.features.get(Feature::StoriesPersonas), Some(true));
        assert_eq!(parsed.features.get(Feature::Reflexions), Some(false));
        assert!(
            written.contains("[features.stories]\nroles = true\npersonas = true\n"),
            "{written}"
        );
        let tree = Tree::load(repo.root()).unwrap();
        let report = report(&tree, &NodePath::new("p/c"));
        assert!(!report.features.is_on(Feature::Epics));
        assert_eq!(
            report.features.source(Feature::Epics),
            Some(&NodePath::new("p"))
        );
        assert!(report.features.is_on(Feature::StoriesPersonas));
        let json = report.json();
        assert_eq!(json["features"]["stories.personas"], true);
        assert_eq!(json["features_from"]["stories.personas"], "p/c");
        assert_eq!(json["features_from"]["questions"], Value::Null);
        assert_eq!(json["inherited"]["releases_from"], "p");
    }

    #[test]
    fn stories_turns_into_a_table_once_personas_sit_beside_it_and_back() {
        let (repo, tree) = sample();
        set(&tree, "p/c", &["stories=off"]).unwrap();
        assert_eq!(read(&repo, "p/c"), "[features]\nstories = false\n");
        set(&tree, "p/c", &["stories.personas=on"]).unwrap();
        let parsed: crate::node::NodeFile = toml::from_str(&read(&repo, "p/c")).unwrap();
        assert_eq!(parsed.features.get(Feature::Stories), Some(false));
        assert_eq!(parsed.features.get(Feature::StoriesPersonas), Some(true));
        set(&tree, "p/c", &["stories=on"]).unwrap();
        let parsed: crate::node::NodeFile = toml::from_str(&read(&repo, "p/c")).unwrap();
        assert_eq!(parsed.features.get(Feature::Stories), Some(true));
        set(
            &tree,
            "p/c",
            &["stories=inherit", "stories.personas=inherit"],
        )
        .unwrap();
        assert_eq!(read(&repo, "p/c"), "");
    }

    #[test]
    fn a_description_is_set_on_one_or_several_lines_and_removed_when_empty() {
        let (repo, tree) = sample();
        let path = NodePath::new("p");
        let described = |description: Option<&str>| Change {
            description: Some(description.map(str::to_owned)),
            features: Vec::new(),
        };
        change(
            &tree,
            &path,
            &described(Some("The \"p\" node.\n\n- Stack: Rust.\n")),
        )
        .unwrap()
        .unwrap();
        let tree = Tree::load(repo.root()).unwrap();
        assert_eq!(
            tree.configs.description(&path),
            Some("The \"p\" node.\n\n- Stack: Rust.\n")
        );
        assert!(
            read(&repo, "p").starts_with("# p\ndescription = \"\"\"\n"),
            "{}",
            read(&repo, "p")
        );
        change(&tree, &path, &described(Some("One line")))
            .unwrap()
            .unwrap();
        assert!(read(&repo, "p").contains("description = \"One line\"\n"));
        change(&tree, &path, &described(None)).unwrap().unwrap();
        assert!(!read(&repo, "p").contains("description"));
    }

    #[test]
    fn an_unknown_feature_value_node_or_an_empty_change_is_refused() {
        let (repo, tree) = sample();
        let before = read(&repo, "p");
        assert!(
            set(&tree, "p", &["tasks=off"])
                .unwrap_err()
                .contains("not a feature")
        );
        assert!(
            set(&tree, "p", &["epics=maybe"])
                .unwrap_err()
                .contains("on, off or inherit")
        );
        assert!(
            set(&tree, "p", &["epics"])
                .unwrap_err()
                .contains("<feature>=")
        );
        assert!(
            set(&tree, "nowhere", &["epics=on"])
                .unwrap_err()
                .contains("not a node")
        );
        assert!(
            set(&tree, "p", &[])
                .unwrap_err()
                .contains("nothing to change")
        );
        assert_eq!(read(&repo, "p"), before);
    }

    #[test]
    fn the_description_says_where_each_feature_comes_from() {
        let (repo, tree) = sample();
        set(&tree, "p/c", &["stories=off", "stories.personas=on"]).unwrap();
        let tree = Tree::load(repo.root()).unwrap();
        let text = describe(&report(&tree, &NodePath::new("p/c")));
        assert!(text.contains("epics             off  from p"), "{text}");
        assert!(text.contains("stories           off  own"), "{text}");
        assert!(
            text.contains("stories.personas  on   own, but stories are off"),
            "{text}"
        );
        assert!(text.contains("questions         on   default"), "{text}");
        assert!(text.contains("releases          from p"), "{text}");
        let written = read(&repo, "p/c");
        let document: DocumentMut = written.parse().unwrap();
        assert_eq!(
            keys(document["features"]["stories"].as_table_like().unwrap()),
            ["enabled", "personas"]
        );
    }
}
