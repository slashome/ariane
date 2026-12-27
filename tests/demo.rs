//! End-to-end tests of the demo content repository, `examples/demo/`
//! (ADR-0032): it is healthy, it uses every status category, item kind,
//! header key and `node.toml` feature at least once in its tree, and every
//! read command answers in JSON on every node, item and release of it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The demo as it is versioned in the repository.
fn demo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/demo")
}

/// Runs the binary with an empty configuration of its own.
fn ariane(config: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ariane"))
        .args(arguments)
        .env("XDG_CONFIG_HOME", config)
        .env_remove("ARIANE_REPO")
        .output()
        .unwrap()
}

/// Copies `from` into `to`, directories included.
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// Every file under `directory` whose name ends with `suffix`.
fn files(directory: &Path, suffix: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files(&path, suffix));
        } else if path.to_string_lossy().ends_with(suffix) {
            found.push(path);
        }
    }
    found
}

/// The header of an item, as a YAML mapping.
fn header(path: &Path) -> yaml_serde::Mapping {
    let text = std::fs::read_to_string(path).unwrap();
    let block = text.split("---\n").nth(1).unwrap();
    yaml_serde::from_str(block).unwrap()
}

/// The schema the binary publishes.
fn schema(config: &Path) -> serde_json::Value {
    serde_json::from_slice(&ariane(config, &["schema", "--json"]).stdout).unwrap()
}

/// The status → category map of the workflow each node of the demo uses: its
/// own, the nearest ancestor's, or the default one.
fn workflows(tree: &Path) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut declared = BTreeMap::new();
    for file in files(tree, "node.toml") {
        let node = file
            .parent()
            .unwrap()
            .strip_prefix(tree)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let table: toml::Table = std::fs::read_to_string(&file).unwrap().parse().unwrap();
        if let Some(entries) = table.get("workflow").and_then(toml::Value::as_array) {
            let statuses = entries
                .iter()
                .map(|entry| {
                    (
                        entry["id"].as_str().unwrap().to_string(),
                        entry["category"].as_str().unwrap().to_string(),
                    )
                })
                .collect();
            declared.insert(node, statuses);
        }
    }
    declared
}

/// The category of `status` in `node`, by the nearest declared workflow.
fn category(
    workflows: &BTreeMap<String, BTreeMap<String, String>>,
    node: &str,
    status: &str,
) -> String {
    let mut path = node.to_string();
    loop {
        if let Some(statuses) = workflows.get(&path) {
            return statuses[status].clone();
        }
        match path.rfind('/') {
            Some(slash) => path.truncate(slash),
            None if !path.is_empty() => path.clear(),
            None => return status.to_string(),
        }
    }
}

#[test]
fn the_demo_is_healthy_even_strictly() {
    let (_directory, root) = demo_repository();
    let config = tempfile::tempdir().unwrap();

    let output = ariane(
        config.path(),
        &[
            "doctor",
            "--all",
            "--strict",
            "--repo",
            root.to_str().unwrap(),
        ],
    );

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn the_demo_uses_every_kind_status_category_and_header_key() {
    let config = tempfile::tempdir().unwrap();
    let schema = schema(config.path());
    let tree = demo().join("tree");
    let workflows = workflows(&tree);
    let mut keys = BTreeSet::new();
    let mut kinds = BTreeSet::new();
    let mut categories = BTreeSet::new();
    let mut question_statuses = BTreeSet::new();
    let mut reflexion_statuses = BTreeSet::new();
    let mut archived = false;

    for file in files(&tree, ".md") {
        let relative = file
            .strip_prefix(&tree)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let parts: Vec<&str> = relative.split('/').collect();
        let kind = parts[parts.len() - 2];
        archived |= parts.contains(&"archives");
        kinds.insert(kind.to_string());
        let header = header(&file);
        keys.extend(header.keys().map(|key| key.as_str().unwrap().to_string()));
        let node = header["node"].as_str().unwrap();
        let status = header.get("status").and_then(|value| value.as_str());
        match (kind, status) {
            ("questions", Some(status)) => {
                question_statuses.insert(status.to_string());
            }
            ("reflexions", Some(status)) => {
                reflexion_statuses.insert(status.to_string());
            }
            ("tasks" | "stories" | "epics", Some(status)) => {
                categories.insert(category(&workflows, node, status));
            }
            _ => {}
        }
    }

    let expected = |list: &serde_json::Value, field: Option<&str>| -> BTreeSet<String> {
        list.as_array()
            .unwrap()
            .iter()
            .map(|entry| match field {
                Some(field) => entry[field].as_str().unwrap().to_string(),
                None => entry.as_str().unwrap().to_string(),
            })
            .collect()
    };
    let missing: Vec<String> = expected(&schema["keys"], Some("name"))
        .difference(&keys)
        .cloned()
        .collect();
    assert!(missing.is_empty(), "header keys used nowhere: {missing:?}");
    assert_eq!(categories, expected(&schema["categories"], Some("id")));
    assert_eq!(
        question_statuses,
        expected(&schema["question_statuses"], None)
    );
    assert_eq!(
        reflexion_statuses,
        expected(&schema["reflexion_statuses"], None)
    );
    assert_eq!(
        kinds,
        [
            "epics",
            "questions",
            "reflexions",
            "ressources",
            "stories",
            "tasks"
        ]
        .map(String::from)
        .into()
    );
    assert!(archived);
}

#[test]
fn the_demo_uses_every_feature_of_node_toml_and_the_calendar() {
    let tree = demo().join("tree");
    let configs: Vec<toml::Table> = files(&tree, "node.toml")
        .iter()
        .map(|file| std::fs::read_to_string(file).unwrap().parse().unwrap())
        .collect();
    let has = |test: &dyn Fn(&toml::Table) -> bool| configs.iter().any(test);
    let releases = |table: &toml::Table| -> Vec<toml::Table> {
        table
            .get("release")
            .and_then(toml::Value::as_array)
            .map(|entries| {
                entries
                    .iter()
                    .map(|entry| entry.as_table().unwrap().clone())
                    .collect()
            })
            .unwrap_or_default()
    };

    for key in [
        "description",
        "repositories",
        "features",
        "fields",
        "workflow",
        "release",
        "estimates",
        "changelog",
        "people",
        "rights",
        "roles",
        "personas",
        "tracker",
        "proxy",
    ] {
        assert!(
            has(&|table| table.contains_key(key)),
            "no node.toml declares {key}"
        );
    }
    for key in ["parking", "target", "closed", "depends_on"] {
        assert!(
            has(&|table| releases(table)
                .iter()
                .any(|release| release.contains_key(key))),
            "no release declares {key}"
        );
    }
    assert!(has(&|table| table
        .get("personas")
        .and_then(toml::Value::as_table)
        .is_some_and(|personas| personas.values().any(|persona| {
            persona
                .get("description")
                .and_then(toml::Value::as_str)
                .is_some_and(|description| description.contains('\n'))
        }))));
    for feature in ["roles", "personas"] {
        assert!(has(&|table| table
            .get("features")
            .and_then(|features| features.get("stories"))
            .and_then(|stories| stories.get(feature))
            .and_then(toml::Value::as_bool)
            .unwrap_or_default()));
    }
    assert!(has(&|table| table
        .get("roles")
        .and_then(toml::Value::as_table)
        .is_some_and(|roles| {
            let held: BTreeSet<&str> = table
                .get("personas")
                .and_then(toml::Value::as_table)
                .into_iter()
                .flat_map(|personas| personas.values())
                .filter_map(|persona| persona.get("role").and_then(toml::Value::as_str))
                .collect();
            roles.values().any(|role| role.get("rights").is_some())
                && roles.keys().any(|role| !held.contains(role.as_str()))
        })));
    assert!(has(&|table| table.get("features").is_some_and(
        |features| features
            .as_table()
            .unwrap()
            .values()
            .any(|value| value.as_bool() == Some(false))
    )));
    assert!(has(&|table| table
        .get("proxy")
        .is_some_and(toml::Value::is_array)));
    assert!(has(&|table| table
        .get("proxy")
        .is_some_and(toml::Value::is_table)));
    assert!(has(&|table| {
        table
            .get("workflow")
            .and_then(toml::Value::as_array)
            .is_some_and(|entries| entries.iter().any(|entry| entry.get("stage").is_some()))
    }));
    let calendar: toml::Table = std::fs::read_to_string(demo().join("calendar.toml"))
        .unwrap()
        .parse()
        .unwrap();
    let busy = calendar["busy"].as_array().unwrap();
    for key in ["label", "every", "since"] {
        assert!(
            busy.iter().any(|slot| slot.get(key).is_some()),
            "no busy slot of the demo declares {key}"
        );
    }
    assert!(demo().join("settings.toml").is_file());
}

/// The demo copied into a temporary directory that `ariane` takes for a
/// content repository.
fn demo_repository() -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("demo");
    copy(&demo(), &root);
    std::fs::create_dir(root.join(".git")).unwrap();
    (directory, root)
}

#[test]
fn every_read_command_answers_in_json_on_every_node_item_and_release() {
    let (_directory, root) = demo_repository();
    let config = tempfile::tempdir().unwrap();
    let repo = root.to_str().unwrap().to_string();
    let tree = demo().join("tree");
    let mut nodes = BTreeSet::new();
    let mut references = BTreeSet::new();
    for file in files(&tree, ".md") {
        let header = header(&file);
        let node = header["node"].as_str().unwrap().to_string();
        references.insert(format!("{node}#{}", header["id"].as_str().unwrap()));
        nodes.insert(node);
    }
    let mut releases = Vec::new();
    for file in files(&tree, "node.toml") {
        let node = file
            .parent()
            .unwrap()
            .strip_prefix(&tree)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let table: toml::Table = std::fs::read_to_string(&file).unwrap().parse().unwrap();
        for release in table
            .get("release")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
        {
            releases.push((node.clone(), release["name"].as_str().unwrap().to_string()));
        }
        nodes.insert(node);
    }

    let mut commands: Vec<Vec<String>> = [
        vec!["tasks", "--all"],
        vec!["questions", "--all"],
        vec!["doctor", "--all"],
        vec!["search", "--all", "café"],
        vec!["search", "--all", "Μῆνιν"],
        vec!["people"],
        vec!["settings"],
        vec!["calendar"],
    ]
    .iter()
    .map(|command| command.iter().map(ToString::to_string).collect())
    .collect();
    for node in &nodes {
        for command in ["roadmap", "calendar", "estimates", "node", "questions"] {
            commands.push(vec![command.to_string(), node.clone()]);
        }
    }
    for reference in &references {
        commands.push(vec!["show".to_string(), reference.clone()]);
    }
    for (node, name) in &releases {
        commands.push(vec![
            "release".into(),
            "changelog".into(),
            node.clone(),
            name.clone(),
        ]);
    }

    let failures: Vec<String> = commands
        .iter()
        .filter_map(|command| {
            let mut arguments: Vec<&str> = command.iter().map(String::as_str).collect();
            arguments.extend(["--json", "--repo", &repo]);
            let output = ariane(config.path(), &arguments);
            let parsed = serde_json::from_slice::<serde_json::Value>(&output.stdout);
            (!output.status.success() || parsed.is_err()).then(|| {
                format!(
                    "ariane {}: {}{}",
                    command.join(" "),
                    output.status,
                    String::from_utf8_lossy(&output.stderr)
                )
            })
        })
        .collect();

    assert!(commands.len() > 150, "{} commands only", commands.len());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_claim_keys_and_the_history_of_the_demo_are_read_back_by_show_and_tasks() {
    let (_directory, root) = demo_repository();
    let config = tempfile::tempdir().unwrap();
    let repo = root.to_str().unwrap();
    let json = |arguments: &[&str]| -> serde_json::Value {
        let mut arguments = arguments.to_vec();
        arguments.extend(["--json", "--repo", repo]);
        serde_json::from_slice(&ariane(config.path(), &arguments).stdout).unwrap()
    };

    let shown = json(&["show", "hermes/express#T001"]);
    let rows = json(&["tasks", "--node", "hermes/express"]);
    let row = |id: &str| {
        rows.as_array()
            .unwrap()
            .iter()
            .find(|row| row["reference"] == format!("hermes/express#{id}"))
            .unwrap()
            .clone()
    };

    assert_eq!(shown["claimed_by"], "hermes");
    assert_eq!(
        shown["history"],
        serde_json::json!([
            "2026-10-06T09:00+02:00 todo ~",
            "2026-10-14T10:20+02:00 in_progress hermes"
        ])
    );
    assert_eq!(row("T001")["history"], shown["history"]);
    assert_eq!(
        row("T002")["history"],
        serde_json::json!(["2026-10-06T09:00+01:00 todo ~"])
    );
    assert_eq!(
        shown["touches"],
        serde_json::json!(["apps/web/tracking/map/"])
    );
    assert_eq!(row("T002")["claimed_by"], serde_json::Value::Null);
    assert_eq!(
        row("T002")["touches"],
        serde_json::json!(["apps/web/tracking/"])
    );
    assert_eq!(
        row("T010")["excludes"],
        serde_json::json!(["hermes/express#T009"])
    );
    assert_eq!(row("T009")["excludes"], serde_json::json!([]));
}
