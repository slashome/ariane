//! The directory of the roles a story is written for (`[roles."<id>"]` of
//! `node.toml`, ADR-0038), as the interface edits it.
//!
//! A role is an actor holding a set of rights ([`crate::rights`]). Roles are
//! declared on a node and inherited by its sub-nodes. This module lists them
//! with the stories that name each and the personas that hold each, and
//! changes them while keeping both true to them: a renamed id is rewritten
//! in the `roles` of every item that names it and in the `role` of every
//! persona that holds it; a role still named or held is not removed — the
//! items and personas are listed instead. `node.toml` is edited in place,
//! comments and order kept.

use anyhow::Result;
use serde::Serialize;

use crate::tree::{NodePath, Tree};
use crate::vocabulary::{self, Refusal, Vocabulary};

/// The table this module edits.
const ROLES: Vocabulary = Vocabulary::Roles;

/// One role as listed, with what names it.
#[derive(Debug, Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// Who acts in this role, in Markdown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The ids of the rights the role holds.
    pub rights: Vec<String>,
    /// The personas that hold this role: an id alone when declared on the
    /// role's node, `<id> (<node>)` below it.
    pub personas: Vec<String>,
    /// References of the items that name this role.
    pub used_by: Vec<String>,
}

/// A node of the directory, with the roles it declares.
#[derive(Debug, Serialize)]
pub struct Directory {
    pub node: NodePath,
    pub roles: Vec<Entry>,
}

/// The nodes within `node` declaring a persona that holds the role `id` as
/// declared at `node`, with the ids of those personas.
fn holders(tree: &Tree, node: &NodePath, id: &str) -> Vec<(NodePath, String)> {
    tree.configs
        .files
        .iter()
        .filter(|(declaring, _)| declaring.is_within(node))
        .filter(|(declaring, _)| {
            vocabulary::declarer(tree, declaring, ROLES, id).as_ref() == Some(node)
        })
        .flat_map(|(declaring, file)| {
            file.personas
                .iter()
                .filter(|(_, persona)| persona.role.as_deref() == Some(id))
                .map(|(persona, _)| (declaring.clone(), persona.clone()))
        })
        .collect()
}

/// How a persona holding a role of `node` is shown: its id, followed by its
/// node when it is declared below.
fn shown(node: &NodePath, holder: &(NodePath, String)) -> String {
    let (declaring, persona) = holder;
    if declaring == node {
        persona.clone()
    } else {
        format!("{persona} ({declaring})")
    }
}

/// The nodes of the directory, with their roles.
pub fn list(tree: &Tree) -> Vec<Directory> {
    vocabulary::listed_nodes(tree)
        .map(|(node, file)| Directory {
            node: node.clone(),
            roles: file
                .roles
                .iter()
                .map(|(id, role)| Entry {
                    id: id.clone(),
                    name: role.name.clone(),
                    description: role.description.clone(),
                    rights: role.rights.clone(),
                    personas: holders(tree, node, id)
                        .iter()
                        .map(|holder| shown(node, holder))
                        .collect(),
                    used_by: vocabulary::references(&vocabulary::items_naming(
                        tree, node, ROLES, id,
                    )),
                })
                .collect(),
        })
        .collect()
}

/// Refuses a right that is not declared, and read, at `node`.
fn check_rights(tree: &Tree, node: &NodePath, rights: &[String]) -> Result<(), Refusal> {
    let effective = tree.configs.effective(node);
    match rights
        .iter()
        .find(|right| !effective.rights.contains_key(*right))
    {
        None => Ok(()),
        Some(right) => Err(Refusal::Invalid(format!(
            "`{right}` is no right of `{node}`: a role holds rights declared under `[rights]`, where `stories.roles` is on"
        ))),
    }
}

/// Declares a role at `node`, holding `rights`, with its description when
/// one is given.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses a bad id, an
/// empty name, an unknown node or right, or an id already declared there.
pub fn add(
    tree: &Tree,
    node: &NodePath,
    id: &str,
    name: &str,
    description: Option<&str>,
    rights: &[String],
) -> Result<Result<(), Refusal>> {
    if !vocabulary::is_id(id) {
        return Ok(Err(vocabulary::bad_id(ROLES, id)));
    }
    if let Err(refusal) = check_rights(tree, node, rights) {
        return Ok(Err(refusal));
    }
    vocabulary::add(tree, node, ROLES, id, name, description, |entry| {
        vocabulary::set_string_list(entry, "rights", rights);
    })
}

/// Changes the name of a role declared at `node`.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown role
/// or an empty name.
pub fn set_name(tree: &Tree, node: &NodePath, id: &str, name: &str) -> Result<Result<(), Refusal>> {
    vocabulary::set_name(tree, node, ROLES, id, name)
}

/// Sets the description of a role declared at `node`; an empty one removes
/// it.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown role.
pub fn set_description(
    tree: &Tree,
    node: &NodePath,
    id: &str,
    description: &str,
) -> Result<Result<(), Refusal>> {
    vocabulary::set_description(tree, node, ROLES, id, description)
}

/// Sets the rights a role declared at `node` holds; none removes the key.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown role
/// or right.
pub fn set_rights(
    tree: &Tree,
    node: &NodePath,
    id: &str,
    rights: &[String],
) -> Result<Result<(), Refusal>> {
    if let Err(refusal) = check_rights(tree, node, rights) {
        return Ok(Err(refusal));
    }
    vocabulary::change(tree, node, ROLES, id, |entry| {
        vocabulary::set_string_list(entry, "rights", rights);
    })
}

/// Renames an id declared at `node`, in `node.toml`, in the `roles` of every
/// item that names it and in the `role` of every persona that holds it;
/// returns the items rewritten.
///
/// # Errors
///
/// Fails when a file cannot be read or written; refuses a bad or taken id, or
/// an unknown role.
pub fn rename(
    tree: &Tree,
    node: &NodePath,
    old: &str,
    new: &str,
) -> Result<Result<Vec<String>, Refusal>> {
    let items = vocabulary::items_naming(tree, node, ROLES, old);
    let holders = holders(tree, node, old);
    if let Err(refusal) = vocabulary::rename(tree, node, ROLES, old, new)? {
        return Ok(Err(refusal));
    }
    for (declaring, persona) in &holders {
        let changed =
            vocabulary::change(tree, declaring, Vocabulary::Personas, persona, |entry| {
                crate::node::set_value(entry, "role", toml_edit::Value::from(new));
            })?;
        if let Err(refusal) = changed {
            return Ok(Err(refusal));
        }
    }
    Ok(Ok(vocabulary::rewrite_items(
        &items,
        ROLES.key(),
        old,
        new,
    )?))
}

/// Removes a role declared at `node`, unless items still name it or
/// personas still hold it.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown,
/// still named or still held role.
pub fn remove(tree: &Tree, node: &NodePath, id: &str) -> Result<Result<(), Refusal>> {
    let mut users = vocabulary::references(&vocabulary::items_naming(tree, node, ROLES, id));
    users.extend(
        holders(tree, node, id)
            .iter()
            .map(|holder| format!("persona {}", shown(node, holder))),
    );
    vocabulary::remove(tree, node, ROLES, id, users)
}

/// Unit tests of the directory of roles and of its changes.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;

    fn sample() -> Repo {
        let repo = Repo::new();
        repo.write(
            "delphi/node.toml",
            "# forge\n[features.stories]\nroles = true\npersonas = true\n\n[rights.share]\nname = \"Partager\"\n\n[rights.admin]\nname = \"Administrer\"\n\n[roles.member]\nname = \"Membre\" # has an account\nrights = [\"share\"]\n\n[personas.penelope]\nname = \"Penelope\"\nrole = \"member\"\n",
        )
        .write(
            "delphi/app/node.toml",
            "[personas.paul]\nname = \"Paul\"\nrole = \"member\"\n",
        )
        .write("delphi/app/stories/S1-a.md", "---\nariane: 3\nnode: delphi/app\nid: S1\ntitle: A\nstatus: todo\nroles: [member]\npersonas: [penelope]\n---\n# A\n");
        repo
    }

    #[test]
    fn the_directory_lists_the_roles_their_rights_personas_and_stories() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let directories = list(&tree);
        let dc = directories
            .iter()
            .find(|directory| directory.node == NodePath::new("delphi"))
            .unwrap();
        assert_eq!(dc.roles[0].id, "member");
        assert_eq!(dc.roles[0].rights, ["share"]);
        assert_eq!(dc.roles[0].personas, ["penelope", "paul (delphi/app)"]);
        assert_eq!(dc.roles[0].used_by, ["delphi/app#S1"]);
    }

    #[test]
    fn adding_checks_the_rights_and_setting_them_keeps_the_file() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let dc = NodePath::new("delphi");
        add(
            &tree,
            &dc,
            "hermes:admin",
            "Admin",
            None,
            &["admin".to_owned()],
        )
        .unwrap()
        .unwrap();
        assert!(matches!(
            add(&tree, &dc, "visitor", "V", None, &["nothing".to_owned()]).unwrap(),
            Err(Refusal::Invalid(_))
        ));
        set_rights(
            &tree,
            &dc,
            "member",
            &["share".to_owned(), "admin".to_owned()],
        )
        .unwrap()
        .unwrap();
        let text = std::fs::read_to_string(repo.root().join("tree/delphi/node.toml")).unwrap();
        assert!(text.starts_with("# forge\n"), "{text}");
        assert!(
            text.contains("name = \"Membre\" # has an account\nrights = [\"share\", \"admin\"]\n"),
            "{text}"
        );
        let tree = Tree::load(repo.root()).unwrap();
        let roles = &tree.configs.effective(&dc).roles;
        assert_eq!(roles["hermes:admin"].rights, ["admin"]);
        set_rights(&tree, &dc, "member", &[]).unwrap().unwrap();
        let tree = Tree::load(repo.root()).unwrap();
        assert!(
            tree.configs.effective(&dc).roles["member"]
                .rights
                .is_empty()
        );
    }

    #[test]
    fn renaming_rewrites_the_stories_and_personas_and_removing_refuses_while_used() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let dc = NodePath::new("delphi");
        assert_eq!(
            remove(&tree, &dc, "member").unwrap(),
            Err(Refusal::Used(vec![
                "delphi/app#S1".to_owned(),
                "persona penelope".to_owned(),
                "persona paul (delphi/app)".to_owned(),
            ]))
        );
        assert_eq!(
            rename(&tree, &dc, "member", "user:member")
                .unwrap()
                .unwrap(),
            ["delphi/app#S1"]
        );
        let tree = Tree::load(repo.root()).unwrap();
        let app = tree.configs.effective(&NodePath::new("delphi/app"));
        assert_eq!(app.personas["paul"].role.as_deref(), Some("user:member"));
        assert_eq!(
            app.personas["penelope"].role.as_deref(),
            Some("user:member")
        );
        let story =
            std::fs::read_to_string(repo.root().join("tree/delphi/app/stories/S1-a.md")).unwrap();
        assert!(story.contains("roles:\n- user:member\n"), "{story}");
        let errors = crate::doctor::diagnose(&tree, None, false)
            .into_iter()
            .filter(|finding| serde_json::to_value(finding.severity).unwrap() == "error")
            .count();
        assert_eq!(errors, 0);
    }
}
