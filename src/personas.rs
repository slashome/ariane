//! The directory of the personas a story is written for (`[personas."<id>"]`
//! of `node.toml`, ADR-0018, ADR-0038), as the interface edits it.
//!
//! Personas are declared on a node and inherited by its sub-nodes, like
//! people ([`crate::people`]). Each holds a role declared under `[roles]`
//! ([`crate::roles`]). This module lists them with the items that name each,
//! and changes them while keeping items true to them: a renamed id is
//! rewritten in the `personas` of every item that names it; a persona still
//! named is not removed — the items are listed instead. A name, a
//! description or a role changes no item. `node.toml` is edited in place,
//! comments and order kept.

use anyhow::Result;
use serde::Serialize;
use toml_edit::value;

use crate::tree::{NodePath, Tree};
use crate::vocabulary::{self, Refusal, Vocabulary};

/// The table this module edits.
const PERSONAS: Vocabulary = Vocabulary::Personas;

/// One persona as listed, and the items written for it.
#[derive(Debug, Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// Who the persona is and what they want, in Markdown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The id of the role the persona holds; `None` until it is given one.
    pub role: Option<String>,
    /// References of the items that name this persona.
    pub used_by: Vec<String>,
}

/// A node of the directory, with the personas it declares.
#[derive(Debug, Serialize)]
pub struct Directory {
    pub node: NodePath,
    pub personas: Vec<Entry>,
}

/// The nodes of the directory, with their personas.
pub fn list(tree: &Tree) -> Vec<Directory> {
    vocabulary::listed_nodes(tree)
        .map(|(node, file)| Directory {
            node: node.clone(),
            personas: file
                .personas
                .iter()
                .map(|(id, persona)| Entry {
                    id: id.clone(),
                    name: persona.name.clone(),
                    description: persona.description.clone(),
                    role: persona.role.clone(),
                    used_by: vocabulary::references(&vocabulary::items_naming(
                        tree, node, PERSONAS, id,
                    )),
                })
                .collect(),
        })
        .collect()
}

/// Refuses a role that is not declared, and read, at `node`.
fn check_role(tree: &Tree, node: &NodePath, role: &str) -> Result<(), Refusal> {
    if tree.configs.effective(node).roles.contains_key(role) {
        return Ok(());
    }
    Err(Refusal::Invalid(format!(
        "`{role}` is no role of `{node}`: a persona holds a role declared under `[roles]`, where `stories.roles` is on"
    )))
}

/// Declares a persona at `node`, holding `role`, with its description when
/// one is given.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses a bad id, an
/// empty name, an unknown node or role, or an id already declared there.
pub fn add(
    tree: &Tree,
    node: &NodePath,
    id: &str,
    name: &str,
    description: Option<&str>,
    role: &str,
) -> Result<Result<(), Refusal>> {
    if !vocabulary::is_id(id) {
        return Ok(Err(vocabulary::bad_id(PERSONAS, id)));
    }
    if let Err(refusal) = check_role(tree, node, role) {
        return Ok(Err(refusal));
    }
    vocabulary::add(tree, node, PERSONAS, id, name, description, |entry| {
        entry.insert("role", value(role));
    })
}

/// Changes the name of a persona declared at `node`.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown
/// persona or an empty name.
pub fn set_name(tree: &Tree, node: &NodePath, id: &str, name: &str) -> Result<Result<(), Refusal>> {
    vocabulary::set_name(tree, node, PERSONAS, id, name)
}

/// Sets the description of a persona declared at `node`; an empty one
/// removes it.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown
/// persona.
pub fn set_description(
    tree: &Tree,
    node: &NodePath,
    id: &str,
    description: &str,
) -> Result<Result<(), Refusal>> {
    vocabulary::set_description(tree, node, PERSONAS, id, description)
}

/// Sets the role of a persona declared at `node`.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown
/// persona or role.
pub fn set_role(tree: &Tree, node: &NodePath, id: &str, role: &str) -> Result<Result<(), Refusal>> {
    if let Err(refusal) = check_role(tree, node, role) {
        return Ok(Err(refusal));
    }
    vocabulary::change(tree, node, PERSONAS, id, |entry| {
        crate::node::set_value(entry, "role", toml_edit::Value::from(role));
    })
}

/// Renames an id declared at `node`, in `node.toml` and in the `personas` of
/// every item that names it; returns the items rewritten.
///
/// # Errors
///
/// Fails when a file cannot be read or written; refuses a bad or taken id, or
/// an unknown persona.
pub fn rename(
    tree: &Tree,
    node: &NodePath,
    old: &str,
    new: &str,
) -> Result<Result<Vec<String>, Refusal>> {
    let items = vocabulary::items_naming(tree, node, PERSONAS, old);
    if let Err(refusal) = vocabulary::rename(tree, node, PERSONAS, old, new)? {
        return Ok(Err(refusal));
    }
    Ok(Ok(vocabulary::rewrite_items(
        &items,
        PERSONAS.key(),
        old,
        new,
    )?))
}

/// Removes a persona declared at `node`, unless items still name it.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown or
/// still named persona.
pub fn remove(tree: &Tree, node: &NodePath, id: &str) -> Result<Result<(), Refusal>> {
    let users = vocabulary::references(&vocabulary::items_naming(tree, node, PERSONAS, id));
    vocabulary::remove(tree, node, PERSONAS, id, users)
}

/// Unit tests of the directory and of its changes.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;

    fn sample() -> Repo {
        let repo = Repo::new();
        repo.write(
            "hermes/node.toml",
            "# the team\n[tracker]\nkind = \"monday\"\naccount = \"acme\"\nboard = 1\n\n[features.stories]\nroles = true\npersonas = true\n\n[roles.hr]\nname = \"RH\"\n\n[roles.member]\nname = \"Member\"\n\n[personas.\"user:rh\"]\nname = \"RH\" # the HR\nrole = \"hr\"\n",
        )
        .write("hermes/lib/stories/S1-a.md", "---\nariane: 3\nnode: hermes/lib\nid: S1\ntitle: A\nstatus: todo\nroles: [hr]\npersonas: [\"user:rh\"]\n---\n# A\n")
        .write("hermes/lib/stories/S2-b.md", "---\nariane: 3\nnode: hermes/lib\nid: S2\ntitle: B\nstatus: todo\n---\n");
        repo
    }

    #[test]
    fn the_directory_lists_the_personas_and_the_items_written_for_them() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let directories = list(&tree);
        assert_eq!(directories.len(), 1);
        assert_eq!(directories[0].personas[0].id, "user:rh");
        assert_eq!(directories[0].personas[0].name, "RH");
        assert_eq!(directories[0].personas[0].used_by, ["hermes/lib#S1"]);
        assert_eq!(directories[0].personas[0].role.as_deref(), Some("hr"));
    }

    #[test]
    fn adding_and_naming_keep_the_file_and_check_their_input() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let hermes = NodePath::new("hermes");
        add(&tree, &hermes, "hermes:dev", "Développeur", None, "member")
            .unwrap()
            .unwrap();
        add(&tree, &hermes, "penelope", "Penelope", None, "member")
            .unwrap()
            .unwrap();
        assert!(matches!(
            add(&tree, &hermes, "hermes:dev", "D", None, "member").unwrap(),
            Err(Refusal::Invalid(_))
        ));
        assert!(matches!(
            add(&tree, &hermes, "Dev", "D", None, "member").unwrap(),
            Err(Refusal::Invalid(_))
        ));
        assert!(matches!(
            add(&tree, &hermes, "dev", "D", None, "nobody").unwrap(),
            Err(Refusal::Invalid(_))
        ));
        set_name(&tree, &hermes, "user:rh", "Responsable RH")
            .unwrap()
            .unwrap();
        let text = std::fs::read_to_string(repo.root().join("tree/hermes/node.toml")).unwrap();
        assert!(text.starts_with("# the team\n"), "{text}");
        let tree = Tree::load(repo.root()).unwrap();
        let personas = &tree.configs.effective(&hermes).personas;
        assert_eq!(personas["hermes:dev"].name, "Développeur");
        assert_eq!(personas["user:rh"].name, "Responsable RH");
        assert_eq!(personas["hermes:dev"].description, None);
        assert_eq!(personas["penelope"].role.as_deref(), Some("member"));
        let tree = Tree::load(repo.root()).unwrap();
        set_role(&tree, &hermes, "penelope", "hr").unwrap().unwrap();
        assert!(matches!(
            set_role(&tree, &hermes, "penelope", "nobody").unwrap(),
            Err(Refusal::Invalid(_))
        ));
        let tree = Tree::load(repo.root()).unwrap();
        assert_eq!(
            tree.configs.effective(&hermes).personas["penelope"]
                .role
                .as_deref(),
            Some("hr")
        );
    }

    #[test]
    fn a_description_is_written_between_triple_quotes_kept_on_rename_and_cleared() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let hermes = NodePath::new("hermes");
        add(
            &tree,
            &hermes,
            "hermes:penelope",
            "Penelope",
            Some("Sends her **parcels** and follows them.\n\nBuys \"\"\" gifts."),
            "member",
        )
        .unwrap()
        .unwrap();
        set_description(&tree, &hermes, "user:rh", "Hires.")
            .unwrap()
            .unwrap();
        let file = repo.root().join("tree/hermes/node.toml");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(
            text.contains("description = \"\"\"\nSends her **parcels** and follows them.\n"),
            "{text}"
        );
        assert!(
            text.contains("name = \"RH\" # the HR\nrole = \"hr\"\ndescription = \"Hires.\"\n"),
            "{text}"
        );
        let tree = Tree::load(repo.root()).unwrap();
        assert_eq!(
            list(&tree)[0].personas[0].description.as_deref(),
            Some("Sends her **parcels** and follows them.\n\nBuys \"\"\" gifts.\n")
        );
        rename(&tree, &hermes, "hermes:penelope", "hermes:pen")
            .unwrap()
            .unwrap();
        let tree = Tree::load(repo.root()).unwrap();
        let personas = &tree.configs.effective(&hermes).personas;
        assert!(
            personas["hermes:pen"]
                .description
                .as_deref()
                .unwrap()
                .starts_with("Sends")
        );
        set_description(&tree, &hermes, "hermes:pen", "  ")
            .unwrap()
            .unwrap();
        assert!(matches!(
            set_description(&tree, &hermes, "hermes:nobody", "X").unwrap(),
            Err(Refusal::Invalid(_))
        ));
        let tree = Tree::load(repo.root()).unwrap();
        assert_eq!(
            tree.configs.effective(&hermes).personas["hermes:pen"].description,
            None
        );
        assert_eq!(
            tree.configs.effective(&hermes).personas["user:rh"]
                .description
                .as_deref(),
            Some("Hires.")
        );
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# the team\n"), "{text}");
    }

    #[test]
    fn renaming_rewrites_the_items_and_removing_refuses_while_named() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let hermes = NodePath::new("hermes");
        assert_eq!(
            remove(&tree, &hermes, "user:rh").unwrap(),
            Err(Refusal::Used(vec!["hermes/lib#S1".to_owned()]))
        );
        assert_eq!(
            rename(&tree, &hermes, "user:rh", "user:hr")
                .unwrap()
                .unwrap(),
            ["hermes/lib#S1"]
        );
        let story =
            std::fs::read_to_string(repo.root().join("tree/hermes/lib/stories/S1-a.md")).unwrap();
        assert!(story.contains("user:hr"), "{story}");
        assert!(!story.contains("user:rh"), "{story}");
        let tree = Tree::load(repo.root()).unwrap();
        let errors = crate::doctor::diagnose(&tree, None, false)
            .into_iter()
            .filter(|finding| serde_json::to_value(finding.severity).unwrap() == "error")
            .count();
        assert_eq!(errors, 0);
        repo.write(
            "hermes/lib/stories/S1-a.md",
            "---\nariane: 3\nnode: hermes/lib\nid: S1\ntitle: A\nstatus: todo\n---\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        remove(&tree, &hermes, "user:hr").unwrap().unwrap();
        let tree = Tree::load(repo.root()).unwrap();
        assert!(tree.configs.effective(&hermes).personas.is_empty());
    }
}
