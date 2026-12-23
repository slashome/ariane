//! The read-only endpoints of the Files page: the host repositories of a node
//! and what their default branch holds (ADR-0041, ADR-0012 amended).
//!
//! A repository is served only when a `node.toml` of the tree declares it and
//! `[clones]` of the configuration gives its clone on this machine. Every path
//! goes through [`host::checked`], and every read through git, on the branch
//! the node configures under `[read_branches]` or else the default branch, as
//! last fetched: nothing outside the repository's history, nothing
//! uncommitted, no symbolic link followed, no file larger than
//! [`host::MAX_FILE_SIZE`] returned.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State as Shared};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;

use super::State;
use crate::host::{self, Checkout};
use crate::tree::NodePath;

/// The query of `GET /api/files/repositories`.
#[derive(Debug, Deserialize)]
pub struct NodeQuery {
    /// The node whose repositories are listed; the home node when empty.
    #[serde(default)]
    pub node: String,
}

/// The query of `GET /api/files/list` and `GET /api/files/read`.
#[derive(Debug, Deserialize)]
pub struct PathQuery {
    /// The node whose `[read_branches]` chooses the branch read; the home
    /// node when empty.
    #[serde(default)]
    pub node: String,
    /// `<owner>/<repo>`.
    pub repository: String,
    /// A path from the root of the repository; the root when empty.
    #[serde(default)]
    pub path: String,
}

/// A JSON error body with its status.
fn error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

/// `GET /api/files/repositories?node=<node>`: the repositories of the node,
/// its own or its nearest ancestor's, the node that declares them, and for
/// each whether it is cloned here, the branch read, and the configured branch
/// the clone lacks when the default one is read instead.
pub async fn repositories(
    Shared(state): Shared<Arc<State>>,
    Query(query): Query<NodeQuery>,
) -> Response {
    let node = NodePath::new(query.node);
    let declared = match state.tree.read() {
        Ok(tree) => host::repositories_of(&tree, &node).map(|(repositories, from)| {
            let read: Vec<(String, Option<String>)> = repositories
                .iter()
                .map(|repository| {
                    let branch = host::read_branch(&tree, &node, repository).map(str::to_owned);
                    (repository.clone(), branch)
                })
                .collect();
            (read, Some(from))
        }),
        Err(_) => {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "the tree lock is poisoned",
            );
        }
    };
    let (repositories, from) = declared.unwrap_or_default();
    let clones = state.clones();
    let listed = tokio::task::spawn_blocking(move || {
        repositories
            .iter()
            .map(|(repository, wanted)| {
                let checkout = Checkout::of(repository, &clones, wanted.as_deref());
                json!({
                    "repository": repository,
                    "cloned": checkout.is_some(),
                    "branch": checkout.as_ref().map(|checkout| checkout.branch.clone()),
                    "missing_branch": checkout.and_then(|checkout| checkout.missing_branch),
                })
            })
            .collect::<Vec<_>>()
    })
    .await;
    match listed {
        Ok(listed) => Json(json!({
            "node": node.as_str(),
            "from": from.map(|from| from.as_str().to_owned()),
            "repositories": listed,
        }))
        .into_response(),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "git did not finish"),
    }
}

/// The clone of `repository` to read, or the response that refuses it: `404`
/// when no `node.toml` declares it, `409` when it has no clone here.
fn checkout(state: &State, node: &str, repository: &str) -> Result<Checkout, Box<Response>> {
    let read = match state.tree.read() {
        Ok(tree) => host::declared(&tree)
            .contains(&repository)
            .then(|| host::read_branch(&tree, &NodePath::new(node), repository).map(str::to_owned)),
        Err(_) => {
            return Err(Box::new(error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "the tree lock is poisoned",
            )));
        }
    };
    let Some(wanted) = read else {
        return Err(Box::new(error(
            StatusCode::NOT_FOUND,
            &format!("no node.toml declares the repository `{repository}`"),
        )));
    };
    Checkout::of(repository, &state.clones(), wanted.as_deref()).ok_or_else(|| {
        Box::new(error(
            StatusCode::CONFLICT,
            &format!("`{repository}` has no clone on this machine: add it under [clones] of the configuration"),
        ))
    })
}

/// `GET /api/files/list?repository=<owner/repo>&path=<dir>`: the entries of a
/// directory of the branch the node reads; `400` for a refused path, `404` when it is
/// not a directory there.
pub async fn list(Shared(state): Shared<Arc<State>>, Query(query): Query<PathQuery>) -> Response {
    if let Err(refused) = host::checked(&query.path) {
        return error(StatusCode::BAD_REQUEST, &format!("{refused:#}"));
    }
    let checkout = match checkout(&state, &query.node, &query.repository) {
        Ok(checkout) => checkout,
        Err(refused) => return *refused,
    };
    let path = query.path.clone();
    let branch = checkout.branch.clone();
    let missing_branch = checkout.missing_branch.clone();
    match tokio::task::spawn_blocking(move || checkout.list(&path)).await {
        Ok(Ok(Some(entries))) => Json(json!({
            "repository": query.repository,
            "branch": branch,
            "missing_branch": missing_branch,
            "path": query.path.trim_end_matches('/'),
            "entries": entries,
        }))
        .into_response(),
        Ok(Ok(None)) => error(
            StatusCode::NOT_FOUND,
            &format!("`{}` is not a directory of {branch}", query.path),
        ),
        Ok(Err(failure)) => error(StatusCode::INTERNAL_SERVER_ERROR, &format!("{failure:#}")),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "git did not finish"),
    }
}

/// `GET /api/files/read?repository=<owner/repo>&path=<file>`: a file of the
/// branch the node reads, as text, or why it is not shown (binary, too large, a
/// symbolic link); `400` for a refused path, `404` when it is not a file there.
pub async fn read(Shared(state): Shared<Arc<State>>, Query(query): Query<PathQuery>) -> Response {
    if let Err(refused) = host::checked(&query.path) {
        return error(StatusCode::BAD_REQUEST, &format!("{refused:#}"));
    }
    let checkout = match checkout(&state, &query.node, &query.repository) {
        Ok(checkout) => checkout,
        Err(refused) => return *refused,
    };
    let path = query.path.clone();
    let branch = checkout.branch.clone();
    let missing_branch = checkout.missing_branch.clone();
    match tokio::task::spawn_blocking(move || checkout.read(&path)).await {
        Ok(Ok(Some(content))) => Json(json!({
            "repository": query.repository,
            "branch": branch,
            "missing_branch": missing_branch,
            "path": query.path,
            "content": content,
        }))
        .into_response(),
        Ok(Ok(None)) => error(
            StatusCode::NOT_FOUND,
            &format!("`{}` is not a file of {branch}", query.path),
        ),
        Ok(Err(failure)) => error(StatusCode::INTERNAL_SERVER_ERROR, &format!("{failure:#}")),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "git did not finish"),
    }
}
