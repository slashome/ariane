//! The directory of the rights roles hold (`[rights."<id>"]` of
//! `node.toml`, ADR-0038), as the interface edits it.
//!
//! Rights are a vocabulary declared on a node and inherited by its
//! sub-nodes; only roles name them ([`crate::roles`]), never a story. This
//! module lists them with the roles that hold each, and changes them while
//! keeping roles true to them: a renamed id is rewritten in the `rights` of
//! every role that holds it; a right still held is not removed — the roles
//! are listed instead. `node.toml` is edited in place, comments and order
//! kept.

use anyhow::Result;
use serde::Serialize;

use crate::tree::{NodePath, Tree};
use crate::vocabulary::{self, Refusal, Vocabulary};

/// The table this module edits.
const RIGHTS: Vocabulary = Vocabulary::Rights;

/// One right as listed, with the roles that hold it.
#[derive(Debug, Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// What the right allows, in Markdown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The roles that hold this right: an id alone when declared on the
    /// right's node, `<id> (<node>)` below it.
    pub roles: Vec<String>,
}

/// A node of the directory, with the rights it declares.
#[derive(Debug, Serialize)]
pub struct Directory {
    pub node: NodePath,
    pub rights: Vec<Entry>,
}

/// The nodes within `node` declaring a role that holds the right `id` as
/// declared at `node`, with the ids of those roles.
fn holders(tree: &Tree, node: &NodePath, id: &str) -> Vec<(NodePath, String)> {
    tree.configs
        .files
        .iter()
        .filter(|(declaring, _)| declaring.is_within(node))
        .filter(|(declaring, _)| {
            vocabulary::declarer(tree, declaring, RIGHTS, id).as_ref() == Some(node)
        })
        .flat_map(|(declaring, file)| {
            file.roles
                .iter()
                .filter(|(_, role)| role.rights.iter().any(|right| right == id))
                .map(|(role, _)| (declaring.clone(), role.clone()))
        })
        .collect()
}

/// How a role holding a right of `node` is shown: its id, followed by its
/// node when it is declared below.
fn shown(node: &NodePath, holder: &(NodePath, String)) -> String {
    let (declaring, role) = holder;
    if declaring == node {
        role.clone()
    } else {
        format!("{role} ({declaring})")
    }
}

/// The nodes of the directory, with their rights.
pub fn list(tree: &Tree) -> Vec<Directory> {
    vocabulary::listed_nodes(tree)
        .map(|(node, file)| Directory {
            node: node.clone(),
            rights: file
                .rights
                .iter()
                .map(|(id, right)| Entry {
                    id: id.clone(),
                    name: right.name.clone(),
                    description: right.description.clone(),
                    roles: holders(tree, node, id)
                        .iter()
                        .map(|holder| shown(node, holder))
                        .collect(),
                })
                .collect(),
        })
        .collect()
}

/// Declares a right at `node`, with its description when one is given.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses a bad id, an
/// empty name, an unknown node, or an id already declared there.
pub fn add(
    tree: &Tree,
    node: &NodePath,
    id: &str,
    name: &str,
    description: Option<&str>,
) -> Result<Result<(), Refusal>> {
    vocabulary::add(tree, node, RIGHTS, id, name, description, |_| {})
}

/// Changes the name of a right declared at `node`.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown
/// right or an empty name.
pub fn set_name(tree: &Tree, node: &NodePath, id: &str, name: &str) -> Result<Result<(), Refusal>> {
    vocabulary::set_name(tree, node, RIGHTS, id, name)
}

/// Sets the description of a right declared at `node`; an empty one removes
/// it.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown
/// right.
pub fn set_description(
    tree: &Tree,
    node: &NodePath,
    id: &str,
    description: &str,
) -> Result<Result<(), Refusal>> {
    vocabulary::set_description(tree, node, RIGHTS, id, description)
}

/// Renames an id declared at `node`, in `node.toml` and in the `rights` of
/// every role that holds it; returns the roles rewritten.
///
/// # Errors
///
/// Fails when a file cannot be read or written; refuses a bad or taken id, or
/// an unknown right.
pub fn rename(
    tree: &Tree,
    node: &NodePath,
    old: &str,
    new: &str,
) -> Result<Result<Vec<String>, Refusal>> {
    let holders = holders(tree, node, old);
    if let Err(refusal) = vocabulary::rename(tree, node, RIGHTS, old, new)? {
        return Ok(Err(refusal));
    }
    for (declaring, role) in &holders {
        let changed = vocabulary::change(tree, declaring, Vocabulary::Roles, role, |entry| {
            let rights: Vec<String> = vocabulary::string_list(entry, "rights")
                .into_iter()
                .map(|right| if right == old { new.to_owned() } else { right })
                .collect();
            vocabulary::set_string_list(entry, "rights", &rights);
        })?;
        if let Err(refusal) = changed {
            return Ok(Err(refusal));
        }
    }
    Ok(Ok(holders
        .iter()
        .map(|holder| shown(node, holder))
        .collect()))
}

/// Removes a right declared at `node`, unless roles still hold it.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown or
/// still held right.
pub fn remove(tree: &Tree, node: &NodePath, id: &str) -> Result<Result<(), Refusal>> {
    let users = holders(tree, node, id)
        .iter()
        .map(|holder| format!("role {}", shown(node, holder)))
        .collect();
    vocabulary::remove(tree, node, RIGHTS, id, users)
}

/// Unit tests of the directory of rights and of its changes.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;

    fn sample() -> Repo {
        let repo = Repo::new();
        repo.write(
            "hermes/node.toml",
            "# hermes\n[features.stories]\nroles = true\n\n[rights.\"hermes:admin\"]\nname = \"Administrer\"\n\n[roles.admin]\nname = \"Admin\"\nrights = [\"hermes:admin\"] # all of it\n",
        )
        .write(
            "hermes/lib/node.toml",
            "[roles.\"user:rh\"]\nname = \"RH\"\nrights = [\"hermes:admin\"]\n",
        )
        .write("hermes/lib/tasks/T1-a.md", "---\nariane: 3\nnode: hermes/lib\nid: T1\ntitle: A\nstatus: todo\n---\n");
        repo
    }

    #[test]
    fn the_directory_lists_the_rights_and_the_roles_holding_them() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let hermes = list(&tree)
            .into_iter()
            .find(|directory| directory.node == NodePath::new("hermes"))
            .unwrap();
        assert_eq!(hermes.rights[0].id, "hermes:admin");
        assert_eq!(hermes.rights[0].roles, ["admin", "user:rh (hermes/lib)"]);
    }

    #[test]
    fn renaming_rewrites_the_roles_and_removing_refuses_while_held() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let hermes = NodePath::new("hermes");
        add(
            &tree,
            &hermes,
            "export",
            "Exporter",
            Some("Downloads the data."),
        )
        .unwrap()
        .unwrap();
        assert!(matches!(
            add(&tree, &hermes, "Export", "E", None).unwrap(),
            Err(Refusal::Invalid(_))
        ));
        assert_eq!(
            remove(&tree, &hermes, "hermes:admin").unwrap(),
            Err(Refusal::Used(vec![
                "role admin".to_owned(),
                "role user:rh (hermes/lib)".to_owned(),
            ]))
        );
        assert_eq!(
            rename(&tree, &hermes, "hermes:admin", "admin")
                .unwrap()
                .unwrap(),
            ["admin", "user:rh (hermes/lib)"]
        );
        let text = std::fs::read_to_string(repo.root().join("tree/hermes/node.toml")).unwrap();
        assert!(
            text.contains("rights = [\"admin\"] # all of it\n"),
            "{text}"
        );
        let tree = Tree::load(repo.root()).unwrap();
        let lib = tree.configs.effective(&NodePath::new("hermes/lib"));
        assert_eq!(lib.roles["user:rh"].rights, ["admin"]);
        assert_eq!(
            lib.rights["export"].description.as_deref(),
            Some("Downloads the data.")
        );
        remove(&tree, &hermes, "export").unwrap().unwrap();
        let tree = Tree::load(repo.root()).unwrap();
        assert!(
            !tree
                .configs
                .effective(&hermes)
                .rights
                .contains_key("export")
        );
    }
}
