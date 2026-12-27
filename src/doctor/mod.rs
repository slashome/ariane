//! `ariane doctor`: checks every item and node against SPEC.md §1.6.
//!
//! Doctor only observes (ADR-0004): there is no write path anywhere in this
//! module or in `check`. It prints its findings grouped by node, or as JSON for
//! agents and scripts, and its exit code says how much human involvement the
//! repairs need:
//!
//! - `0` no error (warnings alone do not fail, unless `--strict`);
//! - `1` every error is repaired by a command, `ariane migrate`;
//! - `2` at least one error needs a human decision;
//! - `3` the diagnosis could not run at all (returned by `main`).

/// The checks themselves.
mod check;
/// The checks of claims, zones, pairs and old claims (ADR-0042 §7).
mod claims;
/// The checks of `depends_on` between items: dropped work and cycles.
mod dependencies;
/// The types of a finding and of its remedy.
mod finding;
/// The checks of an item's dated `history` (ADR-0045 §6).
mod history;

use std::collections::BTreeMap;
use std::process::ExitCode;

use anyhow::Result;

use crate::cli::DoctorArgs;
use crate::tree::{NodePath, Tree};
use finding::Remedy;
pub(crate) use finding::{Check, Finding, Severity};

/// Runs `ariane doctor`: diagnoses the scope, prints the report and returns the
/// exit code.
///
/// # Errors
///
/// Fails only if the findings cannot be serialized to JSON.
pub fn run(tree: &Tree, args: &DoctorArgs, scope: Option<&NodePath>) -> Result<ExitCode> {
    let clones = crate::host::Clones::load();
    let findings = diagnose_with(tree, scope, args.strict, &clones);
    if args.json {
        println!("{}", serde_json::to_string_pretty(&findings)?);
    } else {
        print_report(&findings);
    }
    Ok(ExitCode::from(exit_code(&findings)))
}

/// The files, relative to the repository root, of the items of `scope` whose
/// last `history` line names another status or holder than their header:
/// the `history_mismatch` findings `ariane fix` repairs.
pub(crate) fn history_mismatches(tree: &Tree, scope: Option<&NodePath>) -> Vec<String> {
    let mut found = Vec::new();
    history::history(tree, scope, &mut found);
    found
        .into_iter()
        .filter(|finding| finding.check == finding::Check::HistoryMismatch)
        .filter_map(|finding| finding.path)
        .collect()
}

/// The files, relative to the repository root, of the items of `scope` that
/// have a status and no `history`: the `missing_history` findings `ariane
/// fix` recovers.
pub(crate) fn histories_missing(tree: &Tree, scope: Option<&NodePath>) -> Vec<String> {
    let mut found = Vec::new();
    history::history(tree, scope, &mut found);
    found
        .into_iter()
        .filter(|finding| finding.check == finding::Check::MissingHistory)
        .filter_map(|finding| finding.path)
        .collect()
}

/// What `doctor` finds on the item file `file` alone, read in `tree` within
/// `scope`, host repositories left aside: the checks `ariane new` runs on an
/// item before writing it.
pub(crate) fn findings_on(tree: &Tree, scope: &NodePath, file: &std::path::Path) -> Vec<Finding> {
    let wanted = check::relative(tree, file);
    check::findings(tree, Some(scope))
        .into_iter()
        .filter(|finding| finding.path.as_deref() == Some(wanted.as_str()))
        .collect()
}

/// Collects the findings of `scope`, promoting every warning to an error
/// under `--strict`, without looking at host repositories, and leaving out
/// `missing_history`, which every fixture written without `history` raises.
#[cfg(test)]
pub(crate) fn diagnose(tree: &Tree, scope: Option<&NodePath>, strict: bool) -> Vec<Finding> {
    diagnose_everything(tree, scope, strict)
        .into_iter()
        .filter(|finding| finding.check != finding::Check::MissingHistory)
        .collect()
}

/// [`diagnose`], `missing_history` included.
#[cfg(test)]
pub(crate) fn diagnose_everything(
    tree: &Tree,
    scope: Option<&NodePath>,
    strict: bool,
) -> Vec<Finding> {
    diagnose_with(tree, scope, strict, &crate::host::Clones::default())
}

/// [`diagnose`], with the pointers of the items checked against the default
/// branch of the repositories `clones` holds (ADR-0041).
pub(crate) fn diagnose_with(
    tree: &Tree,
    scope: Option<&NodePath>,
    strict: bool,
    clones: &crate::host::Clones,
) -> Vec<Finding> {
    let mut findings = check::findings(tree, scope);
    check::unfetched_branches(tree, scope, clones, &mut findings);
    check::pointers(tree, scope, clones, &mut findings);
    if strict {
        for finding in &mut findings {
            finding.severity = Severity::Error;
        }
    }
    findings
}

/// The exit code for these findings (see the module documentation).
///
/// `peekable()` lets the function look at the first error without consuming it,
/// so the same iterator can then be checked with `all`.
fn exit_code(findings: &[Finding]) -> u8 {
    let mut errors = findings
        .iter()
        .filter(|finding| finding.severity == Severity::Error)
        .peekable();
    if errors.peek().is_none() {
        0
    } else if errors.all(|finding| finding.remedy.is_command()) {
        1
    } else {
        2
    }
}

/// Prints the findings grouped by node. Files that only need `ariane migrate`
/// are folded into one line per node, so that a tree still on the legacy format
/// does not bury the other findings.
fn print_report(findings: &[Finding]) {
    let mut by_node: BTreeMap<String, Vec<&Finding>> = BTreeMap::new();
    for finding in findings {
        let node = finding
            .node
            .as_ref()
            .map_or_else(|| "(tree)".to_owned(), ToString::to_string);
        by_node.entry(node).or_default().push(finding);
    }
    for (node, findings) in &by_node {
        println!("{node}");
        let (migrate, others): (Vec<&&Finding>, Vec<&&Finding>) =
            findings.iter().partition(|finding| finding.needs_migrate());
        if let Some(first) = migrate.first() {
            println!(
                "  {:7}  {} item{} without a current versioned header",
                first.severity.label(),
                migrate.len(),
                if migrate.len() == 1 { "" } else { "s" },
            );
            print_remedy(&first.remedy);
        }
        for finding in others {
            match &finding.path {
                Some(path) => println!(
                    "  {:7}  {path}: {}",
                    finding.severity.label(),
                    finding.message
                ),
                None => println!("  {:7}  {}", finding.severity.label(), finding.message),
            }
            print_remedy(&finding.remedy);
        }
    }
    println!("{}", summary(findings));
}

/// Prints the remedy line under a finding.
fn print_remedy(remedy: &Remedy) {
    match remedy {
        Remedy::Command { command } => println!("           → {command}"),
        Remedy::Human { resolutions } => {
            println!("           → either: {}", resolutions.join(" | "))
        }
    }
}

/// The closing line: errors, warnings, nodes concerned and files needing migration.
fn summary(findings: &[Finding]) -> String {
    if findings.is_empty() {
        return "doctor: healthy".to_owned();
    }
    let errors = findings
        .iter()
        .filter(|finding| finding.severity == Severity::Error)
        .count();
    let warnings = findings.len() - errors;
    let migrate = findings
        .iter()
        .filter(|finding| finding.needs_migrate())
        .count();
    let nodes = findings
        .iter()
        .map(|finding| finding.node.as_ref())
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    format!(
        "doctor: {errors} error{}, {warnings} warning{} across {nodes} node{}; {migrate} item{} need `ariane migrate`",
        plural(errors),
        plural(warnings),
        plural(nodes),
        plural(migrate),
    )
}

/// `"s"` unless `count` is one.
fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

/// Unit tests of every SPEC.md §1.6 row, of scoping, `--strict` and exit codes.
#[cfg(test)]
mod tests {
    use super::finding::Check;
    use super::*;
    use crate::tree::fixture::Repo;

    /// A `node.toml` declaring custom fields and a talos-like workflow.
    const WORKFLOW: &str = r#"
[fields.mod]
type = "string"
required = true

[fields.tests]
type = "list<string>"

[fields.type]
type = "enum"
values = ["code", "test"]

[[workflow]]
id = "a-faire"
label = "À faire"
category = "todo"

[[workflow]]
id = "valide"
label = "Validé"
category = "done"
"#;

    #[test]
    fn repositories_are_owner_slash_name_and_named_once() {
        let repo = Repo::new();
        repo.write(
            "hermes/node.toml",
            "repositories = [\"hermes/express\", \"express\", \"hermes/express\"]\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        let messages: Vec<String> = diagnose(&tree, None, false)
            .into_iter()
            .filter(|finding| finding.check == Check::InvalidRepository)
            .map(|finding| finding.message)
            .collect();
        assert_eq!(messages.len(), 2, "{messages:?}");
        assert!(messages[0].contains("`express`"));
        assert!(messages[1].contains("twice"));
    }

    #[test]
    fn read_branches_are_checked_and_an_unfetched_one_is_reported() {
        let express = crate::host::fixture::clone_of(&[("README.md", b"x")]);
        let repo = Repo::new();
        repo.write(
            "hermes/node.toml",
            "repositories = [\"hermes/express\"]\n\n[read_branches]\n\"hermes/express\" = \"develop\"\n\"hermes/site\" = \"main\"\nexpress = \"main\"\n",
        )
        .write(
            "minos/node.toml",
            "repositories = [\"minos/labyrinth\"]\n\n[read_branches]\n\"minos/labyrinth\" = \"a..b\"\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        let clones = crate::host::Clones(
            [("hermes/express".to_owned(), express.path().to_path_buf())]
                .into_iter()
                .collect(),
        );
        let reported: Vec<(Check, Severity, String)> = diagnose_with(&tree, None, false, &clones)
            .into_iter()
            .filter(|finding| {
                matches!(
                    finding.check,
                    Check::InvalidReadBranch | Check::MissingReadBranch
                )
            })
            .map(|finding| (finding.check, finding.severity, finding.message))
            .collect();
        assert_eq!(reported.len(), 4, "{reported:?}");
        assert!(reported.iter().any(|(check, severity, message)| *check
            == Check::InvalidReadBranch
            && *severity == Severity::Error
            && message.contains("`express`")));
        assert!(reported.iter().any(|(check, severity, message)| *check
            == Check::InvalidReadBranch
            && *severity == Severity::Error
            && message.contains("`a..b`")));
        assert!(reported.iter().any(|(check, severity, message)| *check
            == Check::InvalidReadBranch
            && *severity == Severity::Warning
            && message.contains("`hermes/site`")));
        assert!(reported.iter().any(|(check, severity, message)| *check
            == Check::MissingReadBranch
            && *severity == Severity::Warning
            && message.contains("origin/develop")
            && message.contains("origin/main is read instead")));
    }

    #[test]
    fn a_pointer_is_reported_broken_or_ambiguous_only_when_every_repository_is_cloned() {
        let express =
            crate::host::fixture::clone_of(&[("docs/shared.md", b"x"), ("docs/routes.md", b"x")]);
        let site = crate::host::fixture::clone_of(&[("docs/shared.md", b"x")]);
        let repo = Repo::new();
        repo.write(
            "hermes/node.toml",
            "repositories = [\"hermes/express\", \"hermes/site\"]\n",
        )
        .write(
            "hermes/ressources/D001-docs.md",
            "---\nariane: 3\nnode: hermes\nid: D001\ntitle: Docs\ncreated: 2026-11-01\n---\n\n[docs/routes.md] [docs/shared.md] [gone](docs/gone.md) [item](../tasks/T9-x.md)\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        let both = crate::host::Clones(
            [
                ("hermes/express", express.path()),
                ("hermes/site", site.path()),
            ]
            .into_iter()
            .map(|(name, path)| (name.to_owned(), path.to_path_buf()))
            .collect(),
        );
        let reported: Vec<(Check, Severity, String)> = diagnose_with(&tree, None, false, &both)
            .into_iter()
            .filter(|finding| {
                matches!(
                    finding.check,
                    Check::BrokenPointer | Check::AmbiguousPointer
                )
            })
            .map(|finding| (finding.check, finding.severity, finding.message))
            .collect();
        assert_eq!(reported.len(), 2, "{reported:?}");
        assert_eq!(reported[0].0, Check::AmbiguousPointer);
        assert!(reported[0].2.contains("docs/shared.md"));
        assert_eq!(reported[1].0, Check::BrokenPointer);
        assert_eq!(reported[1].1, Severity::Warning);
        assert!(reported[1].2.contains("docs/gone.md"));
        let one = crate::host::Clones(
            [("hermes/express".to_owned(), express.path().to_path_buf())]
                .into_iter()
                .collect(),
        );
        assert!(
            diagnose_with(&tree, None, false, &one)
                .iter()
                .all(|finding| finding.check != Check::BrokenPointer),
            "with hermes/site not cloned here, a missing path cannot be told"
        );
        assert!(diagnose(&tree, None, false).iter().all(|finding| !matches!(
            finding.check,
            Check::BrokenPointer | Check::AmbiguousPointer
        )));
    }

    /// The text of a version-3 task of `node` with id `id`, plus `extra` header lines.
    fn task(node: &str, id: &str, extra: &str) -> String {
        format!(
            "---\nariane: 3\nnode: {node}\nid: {id}\ntitle: Title {id}\nstatus: a-faire\nmod: M\n{extra}---\n# {id}\n"
        )
    }

    /// A repository with one node and its `node.toml`.
    fn base() -> Repo {
        let repo = Repo::new();
        repo.write("p/node.toml", WORKFLOW);
        repo
    }

    /// The checks that fire on the whole repository, sorted.
    fn checks(repo: &Repo) -> Vec<Check> {
        let tree = Tree::load(repo.root()).unwrap();
        diagnose(&tree, None, false)
            .into_iter()
            .map(|finding| finding.check)
            .collect()
    }

    /// Asserts that exactly one check fires, and that it is `expected`.
    fn only(repo: &Repo, expected: Check) {
        assert_eq!(checks(repo), vec![expected]);
    }

    #[test]
    fn a_conforming_tree_is_healthy() {
        let repo = base();
        repo.write("p/tasks/T1-a.md", &task("p", "T1", "tests: [a]\ntype: code\nparent: T2\n"))
            .write("p/tasks/T2-b.md", &task("p", "T2", "depends_on: [p#T1]\nsize: 1\nimpact: high\npriority: low\ncreated: 2026-10-20\nrelease: \"1.0\"\nexternal: [monday:12]\nrefs: [ADR-0008]\nbranches: [slashome/ariane:develop]\npull_requests: [https://github.com/slashome/ariane/pull/19]\n"))
            .write("p/reflexions/R1-r.md", "---\nariane: 3\nnode: p\nid: R1\ntitle: R\nstatus: open\nmod: M\n---\n")
            .write("p/ressources/S1-s.md", "---\nariane: 3\nnode: p\nid: S1\ntitle: S\nmod: M\n---\n")
            .write("p/archives/tasks/T3-c.md", &task("p", "T3", "").replace("a-faire", "valide"));
        assert_eq!(checks(&repo), vec![]);
        let tree = Tree::load(repo.root()).unwrap();
        assert_eq!(exit_code(&diagnose(&tree, None, false)), 0);
    }

    #[test]
    fn a_branch_or_a_pull_request_in_the_wrong_form_is_reported() {
        let repo = base();
        repo.write(
            "p/tasks/T1-a.md",
            &task(
                "p",
                "T1",
                "branches: [develop]\npull_requests: [https://github.com/x/y/pull/1]\n",
            ),
        );
        only(&repo, Check::WrongType);
        let repo = base();
        repo.write(
            "p/tasks/T1-a.md",
            &task("p", "T1", "pull_requests: [\"#19\"]\n"),
        );
        only(&repo, Check::WrongType);
    }

    /// A node `c` with the default workflow, one repository and one person.
    fn claims_base() -> Repo {
        let repo = Repo::new();
        repo.write(
            "c/node.toml",
            "repositories = [\"hermes/express\"]\n\n[people.daedalus]\nname = \"Daedalus\"\n",
        );
        repo
    }

    /// The text of an item of node `c` with `id`, `status` and extra header
    /// lines.
    fn work(id: &str, status: &str, extra: &str) -> String {
        format!("---\nariane: 3\nnode: c\nid: {id}\ntitle: {id}\nstatus: {status}\n{extra}---\n")
    }

    /// The findings of the whole repository, as `(check, severity, message)`.
    fn reported(repo: &Repo) -> Vec<(Check, Severity, String)> {
        let tree = Tree::load(repo.root()).unwrap();
        diagnose(&tree, None, false)
            .into_iter()
            .map(|finding| (finding.check, finding.severity, finding.message))
            .collect()
    }

    #[test]
    fn the_claim_keys_are_read_on_work_and_checked_for_their_type() {
        let repo = claims_base();
        repo.write(
            "c/tasks/T1-a.md",
            &work(
                "T1",
                "in_progress",
                "claimed_by: agent:7f3c2a91\ntouches: [src/api/, hermes/express:web/map.ts]\nexcludes: [T2]\n",
            ),
        )
        .write("c/tasks/T2-b.md", &work("T2", "todo", ""));
        assert_eq!(checks(&repo), vec![]);
        repo.write(
            "c/tasks/T1-a.md",
            &work("T1", "in_progress", "claimed_by: [daedalus]\n"),
        );
        only(&repo, Check::WrongType);
        repo.write(
            "c/tasks/T1-a.md",
            &work("T1", "in_progress", "claimed_by: ''\n"),
        );
        only(&repo, Check::WrongType);
        repo.write("c/tasks/T1-a.md", &work("T1", "todo", "touches: src/api\n"));
        only(&repo, Check::WrongType);
        repo.write("c/tasks/T1-a.md", &work("T1", "todo", "excludes: T2\n"));
        only(&repo, Check::WrongType);
        repo.write("c/tasks/T1-a.md", &work("T1", "todo", "excludes: [T9]\n"));
        only(&repo, Check::DanglingReference);
    }

    #[test]
    fn a_claim_key_outside_its_kinds_is_misplaced_and_reported_once() {
        let repo = claims_base();
        repo.write(
            "c/stories/S1-s.md",
            &work("S1", "todo", "excludes: [T1]\ntouches: [src/]\n"),
        )
        .write("c/tasks/T1-a.md", &work("T1", "todo", ""));
        let found = reported(&repo);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, Check::MisplacedClaimKey);
        assert_eq!(found[0].1, Severity::Warning);
        assert!(found[0].2.contains("`touches`"), "{}", found[0].2);
        repo.write(
            "c/questions/Q1-q.md",
            &work(
                "Q1",
                "open",
                "asked_to: [daedalus]\nclaimed_by: daedalus\nexcludes: [T1]\n",
            ),
        )
        .write("c/stories/S1-s.md", &work("S1", "todo", ""));
        assert_eq!(
            checks(&repo),
            vec![Check::MisplacedClaimKey, Check::MisplacedClaimKey]
        );
        assert!(
            !checks(&repo).contains(&Check::DiscouragedKey),
            "a misplaced claim key is not also discouraged"
        );
    }

    #[test]
    fn a_claimant_is_an_agent_or_a_declared_handle() {
        let repo = claims_base();
        for holder in ["daedalus", "agent:5d2e7b10", "agent:5d2e7b10/a91.x_y-z"] {
            repo.write(
                "c/tasks/T1-a.md",
                &work("T1", "in_progress", &format!("claimed_by: '{holder}'\n")),
            );
            assert_eq!(checks(&repo), vec![], "{holder}");
        }
        for holder in ["agent:", "agent:5d2e/", "agent:-x", "Daedalus", "minos"] {
            repo.write(
                "c/tasks/T1-a.md",
                &work("T1", "in_progress", &format!("claimed_by: '{holder}'\n")),
            );
            let found = reported(&repo);
            assert_eq!(found.len(), 1, "{holder}: {found:?}");
            assert_eq!(found[0].0, Check::InvalidClaimant, "{holder}");
            assert_eq!(found[0].1, Severity::Error);
        }
        assert!(reported(&repo)[0].2.contains("no one declared"));
    }

    /// The `history` key of a header, one line per entry.
    fn history(lines: &[&str]) -> String {
        let mut text = "history:\n".to_owned();
        for line in lines {
            text.push_str(&format!("- '{line}'\n"));
        }
        text
    }

    #[test]
    fn a_history_that_reads_in_order_and_ends_on_the_header_is_no_finding() {
        let repo = claims_base();
        let task_history = history(&[
            "2026-12-20T09:00+01:00 a-faire ~",
            "2026-12-27T10:00+02:00 in_progress agent:3f2a/t1",
            "2026-12-27T09:30+01:00 in_progress daedalus",
            "2026-12-27T09:30+01:00 in_progress daedalus",
        ]);
        repo.write(
            "c/tasks/T1-a.md",
            &work(
                "T1",
                "in_progress",
                &format!("claimed_by: daedalus\n{task_history}"),
            ),
        )
        .write(
            "c/tasks/T2-b.md",
            &work(
                "T2",
                "todo",
                &history(&[
                    "2026-12-20T09:00+01:00 todo",
                    "2026-12-21T09:00+01:00 in_progress minos",
                    "2026-12-22T09:00+01:00 todo",
                ]),
            ),
        )
        .write(
            "c/stories/S1-s.md",
            &work("S1", "todo", &history(&["2026-12-20T09:00+01:00 todo"])),
        )
        .write("c/epics/E1-e.md", &work("E1", "backlog", "history: []\n"))
        .write(
            "c/reflexions/R1-r.md",
            &work(
                "R1",
                "trial",
                &history(&[
                    "2026-12-20T09:00+01:00 open ~",
                    "2026-12-21T09:00+01:00 trial",
                ]),
            ),
        )
        .write(
            "c/questions/Q1-q.md",
            &work(
                "Q1",
                "open",
                &format!(
                    "asked_to: [daedalus]\n{}",
                    history(&["2026-12-20T09:00+01:00 open"])
                ),
            ),
        )
        .write("c/tasks/T3-c.md", &work("T3", "todo", ""));
        assert_eq!(reported(&repo), vec![]);
    }

    #[test]
    fn a_history_line_that_does_not_read_is_invalid_and_holds_back_the_other_checks() {
        let repo = claims_base();
        for (extra, count) in [
            ("history: 2026-12-20T09:00+01:00 todo\n".to_owned(), 1),
            ("history:\n- 3\n- [todo]\n".to_owned(), 2),
            (history(&["2026-12-20 todo"]), 1),
            (history(&["2026-12-20T09:00+01:00 todo Daedalus"]), 1),
            (
                history(&[
                    "2026-12-20T09:00+01:00 todo daedalus ?",
                    "2026-12-20T09:00+01:00 Todo",
                ]),
                2,
            ),
            (
                history(&[
                    "2026-12-21T09:00+01:00 done",
                    "2026-12-20T09:00+01:00 todo agent:",
                ]),
                1,
            ),
        ] {
            repo.write("c/tasks/T1-a.md", &work("T1", "todo", &extra));
            let found = reported(&repo);
            assert_eq!(found.len(), count, "{extra}: {found:?}");
            for (check, severity, _) in &found {
                assert_eq!(
                    (*check, *severity),
                    (Check::InvalidHistory, Severity::Error),
                    "{extra}"
                );
            }
        }
        assert!(
            reported(&repo)[0].2.contains("`agent:` is neither"),
            "{:?}",
            reported(&repo)
        );
    }

    #[test]
    fn a_holder_in_the_history_of_another_kind_than_a_task_is_invalid() {
        let repo = claims_base();
        repo.write(
            "c/stories/S1-s.md",
            &work(
                "S1",
                "todo",
                &history(&["2026-12-20T09:00+01:00 todo daedalus"]),
            ),
        );
        let found = reported(&repo);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, Check::InvalidHistory);
        assert!(found[0].2.contains("holder on a story"), "{}", found[0].2);
        repo.write(
            "c/tasks/T1-a.md",
            &work("T1", "todo", &history(&["2026-12-20T09:00+01:00 todo"])),
        )
        .write("c/stories/S1-s.md", &work("S1", "todo", ""));
        assert_eq!(reported(&repo), vec![]);
    }

    #[test]
    fn a_ressource_must_not_carry_a_history() {
        let repo = claims_base();
        repo.write(
            "c/ressources/D1-d.md",
            &format!(
                "---\nariane: 3\nnode: c\nid: D1\ntitle: D\n{}---\n",
                history(&["2026-12-20T09:00+01:00 todo"])
            ),
        );
        only(&repo, Check::ForbiddenKey);
    }

    #[test]
    fn history_lines_out_of_chronological_order_are_reported_once() {
        let repo = claims_base();
        repo.write(
            "c/tasks/T1-a.md",
            &work(
                "T1",
                "todo",
                &history(&[
                    "2026-12-21T09:00+01:00 todo",
                    "2026-12-21T09:30+02:00 in_progress",
                    "2026-12-20T09:00+01:00 done",
                    "2026-12-19T09:00+01:00 todo",
                ]),
            ),
        );
        let found = reported(&repo);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, Check::HistoryOutOfOrder);
        assert_eq!(found[0].1, Severity::Warning);
        assert!(
            found[0].2.contains("`2026-12-21T09:30+02:00 in_progress` is dated before the line above it, `2026-12-21T09:00+01:00 todo`"),
            "{}",
            found[0].2
        );
    }

    #[test]
    fn a_last_line_that_disagrees_with_the_status_or_the_holder_is_a_mismatch() {
        let repo = claims_base();
        for (status, extra, lines, said) in [
            (
                "todo",
                "",
                vec!["2026-12-20T09:00+01:00 backlog"],
                "the status `backlog` where `status` is `todo`",
            ),
            (
                "in_progress",
                "claimed_by: daedalus\n",
                vec!["2026-12-20T09:00+01:00 in_progress"],
                "no holder where `claimed_by` is `daedalus`",
            ),
            (
                "in_progress",
                "",
                vec!["2026-12-20T09:00+01:00 in_progress daedalus"],
                "the holder `daedalus` where nobody holds the task",
            ),
            (
                "in_progress",
                "claimed_by: daedalus\n",
                vec!["2026-12-20T09:00+01:00 in_progress agent:3f2a"],
                "the holder `agent:3f2a` where `claimed_by` is `daedalus`",
            ),
            (
                "in_progress",
                "claimed_by: daedalus\n",
                vec!["2026-12-20T09:00+01:00 todo"],
                "the status `todo` where `status` is `in_progress`, and no holder",
            ),
        ] {
            repo.write(
                "c/tasks/T1-a.md",
                &work("T1", status, &format!("{extra}{}", history(&lines))),
            );
            let tree = Tree::load(repo.root()).unwrap();
            let found = diagnose(&tree, None, false);
            assert_eq!(found.len(), 1, "{said}: {found:?}");
            assert_eq!(found[0].check, Check::HistoryMismatch);
            assert_eq!(found[0].severity, Severity::Warning);
            assert!(found[0].message.contains(said), "{}", found[0].message);
            assert_eq!(
                found[0].remedy,
                Remedy::Command {
                    command: "ariane fix --node c".to_owned()
                }
            );
        }
        repo.write(
            "c/stories/S1-s.md",
            &work("S1", "todo", &history(&["2026-12-20T09:00+01:00 backlog"])),
        )
        .write("c/tasks/T1-a.md", &work("T1", "todo", ""));
        assert_eq!(checks(&repo), vec![Check::HistoryMismatch]);
    }

    #[test]
    fn an_item_with_a_status_and_no_history_is_missing_it_and_fix_recovers_it() {
        let repo = claims_base();
        repo.write(
            "c/tasks/T1-a.md",
            &work("T1", "in_progress", "claimed_by: daedalus\n"),
        )
        .write(
            "c/stories/S1-s.md",
            &work("S1", "todo", &history(&["2026-12-20T09:00+01:00 todo"])),
        )
        .write(
            "c/ressources/D1-d.md",
            "---\nariane: 3\nnode: c\nid: D1\ntitle: D\ncreated: 2026-10-01\n---\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        let found = diagnose_everything(&tree, None, false);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].check, Check::MissingHistory);
        assert_eq!(found[0].severity, Severity::Warning);
        assert_eq!(found[0].path.as_deref(), Some("tree/c/tasks/T1-a.md"));
        assert_eq!(
            found[0].remedy,
            Remedy::Command {
                command: "ariane fix --node c".to_owned()
            }
        );
        assert_eq!(histories_missing(&tree, None), ["tree/c/tasks/T1-a.md"]);
    }

    #[test]
    fn a_claim_outside_the_categories_it_lasts_in_is_stale() {
        let repo = claims_base();
        for status in ["in_progress", "waiting", "blocked"] {
            let extra = if status == "waiting" {
                "claimed_by: daedalus\nwaiting_for: [daedalus]\n"
            } else {
                "claimed_by: daedalus\n"
            };
            repo.write("c/tasks/T1-a.md", &work("T1", status, extra));
            assert_eq!(checks(&repo), vec![], "{status}");
        }
        for status in ["backlog", "todo", "done", "dropped"] {
            repo.write(
                "c/tasks/T1-a.md",
                &work("T1", status, "claimed_by: daedalus\n"),
            );
            let tree = Tree::load(repo.root()).unwrap();
            let found = diagnose(&tree, None, false);
            assert_eq!(found.len(), 1, "{status}: {found:?}");
            assert_eq!(found[0].check, Check::StaleClaim);
            assert_eq!(found[0].severity, Severity::Warning);
            assert!(
                matches!(&found[0].remedy, Remedy::Human { resolutions } if resolutions[0].contains("ariane unclaim c#T1 --force")),
                "{:?}",
                found[0].remedy
            );
        }
    }

    #[test]
    fn an_in_progress_task_without_a_claim_is_no_finding() {
        let repo = claims_base();
        repo.write("c/tasks/T1-a.md", &work("T1", "in_progress", ""));
        assert_eq!(checks(&repo), vec![]);
    }

    #[test]
    fn a_touch_is_a_path_of_a_repository_of_the_node_named_once() {
        let repo = claims_base();
        repo.write(
            "c/tasks/T1-a.md",
            &work(
                "T1",
                "todo",
                "touches: [Cargo.toml, src/, 'hermes/express:docs/new.md']\n",
            ),
        );
        assert_eq!(checks(&repo), vec![]);
        for entry in [
            "/src",
            "src//api",
            "./src",
            "src/../x",
            "'src\\x'",
            "''",
            "'hermes/express/x:src'",
        ] {
            repo.write(
                "c/tasks/T1-a.md",
                &work("T1", "todo", &format!("touches: [{entry}]\n")),
            );
            assert_eq!(checks(&repo), vec![Check::InvalidTouch], "{entry}");
        }
        repo.write(
            "c/tasks/T1-a.md",
            &work("T1", "todo", "touches: ['hermes/site:src']\n"),
        );
        let found = reported(&repo);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].2.contains("`hermes/site`"), "{}", found[0].2);
        repo.write(
            "c/tasks/T1-a.md",
            &work("T1", "todo", "touches: [src/, 'hermes/express:src']\n"),
        );
        assert_eq!(checks(&repo), vec![Check::InvalidTouch]);
        repo.write(
            "c/node.toml",
            "repositories = [\"hermes/express\", \"hermes/site\"]\n",
        )
        .write(
            "c/tasks/T1-a.md",
            &work("T1", "todo", "touches: [src/, 'hermes/site:src']\n"),
        );
        let found = reported(&repo);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, Check::InvalidTouch);
        assert!(found[0].2.contains("bare path"), "{}", found[0].2);
    }

    #[test]
    fn an_exclude_names_other_work_outside_its_own_story_and_epic() {
        let repo = claims_base();
        repo.write("c/epics/E1-e.md", &work("E1", "todo", ""))
            .write("c/stories/S1-s.md", &work("S1", "todo", "parent: E1\n"))
            .write("c/stories/S2-s.md", &work("S2", "todo", ""))
            .write("c/tasks/T1-a.md", &work("T1", "todo", "parent: S1\n"))
            .write(
                "c/tasks/T2-a.md",
                &work("T2", "todo", "excludes: [T1, S1, E1, S2]\n"),
            )
            .write("c/reflexions/R1-r.md", &work("R1", "open", ""));
        assert_eq!(checks(&repo), vec![]);
        for (file, text) in [
            ("c/tasks/T2-a.md", work("T2", "todo", "excludes: [R1]\n")),
            ("c/tasks/T2-a.md", work("T2", "todo", "excludes: [T2]\n")),
            (
                "c/tasks/T1-a.md",
                work("T1", "todo", "parent: S1\nexcludes: [S1]\n"),
            ),
            (
                "c/tasks/T1-a.md",
                work("T1", "todo", "parent: S1\nexcludes: [E1]\n"),
            ),
            (
                "c/stories/S1-s.md",
                work("S1", "todo", "parent: E1\nexcludes: [T1]\n"),
            ),
            ("c/epics/E1-e.md", work("E1", "todo", "excludes: [S1]\n")),
            ("c/epics/E1-e.md", work("E1", "todo", "excludes: [T1]\n")),
        ] {
            let repo = claims_base();
            repo.write("c/epics/E1-e.md", &work("E1", "todo", ""))
                .write("c/stories/S1-s.md", &work("S1", "todo", "parent: E1\n"))
                .write("c/tasks/T1-a.md", &work("T1", "todo", "parent: S1\n"))
                .write("c/tasks/T2-a.md", &work("T2", "todo", ""))
                .write("c/reflexions/R1-r.md", &work("R1", "open", ""))
                .write(file, &text);
            let found = reported(&repo);
            assert_eq!(found.len(), 1, "{text}: {found:?}");
            assert_eq!(found[0].0, Check::InvalidExclude, "{text}");
            assert_eq!(found[0].1, Severity::Error);
        }
    }

    #[test]
    fn two_held_tasks_concurrent_by_zone_or_by_pair_are_reported_once() {
        let repo = claims_base();
        repo.write(
            "c/tasks/T1-a.md",
            &work(
                "T1",
                "in_progress",
                "claimed_by: daedalus\ntouches: [src/api]\n",
            ),
        )
        .write(
            "c/tasks/T2-a.md",
            &work("T2", "in_progress", "touches: [src/apix, src/web]\n"),
        )
        .write(
            "c/tasks/T3-a.md",
            &work("T3", "todo", "touches: [src/api/x.rs]\n"),
        );
        assert_eq!(checks(&repo), vec![], "a free task may share a zone");
        repo.write(
            "c/tasks/T3-a.md",
            &work(
                "T3",
                "in_progress",
                "claimed_by: agent:5d2e7b10\ntouches: [src/api/x.rs]\n",
            ),
        );
        let found = reported(&repo);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, Check::ConcurrentClaims);
        assert_eq!(found[0].1, Severity::Warning);
        assert!(found[0].2.contains("`c#T1` and `c#T3`"), "{}", found[0].2);
        assert!(found[0].2.contains("touches"), "{}", found[0].2);
        repo.write("c/tasks/T3-a.md", &work("T3", "todo", ""))
            .write("c/stories/S1-s.md", &work("S1", "todo", "excludes: [T1]\n"))
            .write(
                "c/tasks/T4-a.md",
                &work("T4", "in_progress", "parent: S1\n"),
            );
        let found = reported(&repo);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, Check::ConcurrentClaims);
        assert!(found[0].2.contains("`excludes`"), "{}", found[0].2);
    }

    /// Runs git in `root` with a fixed identity and, when given, a fixed
    /// commit date.
    fn git(root: &std::path::Path, date: Option<&str>, args: &[&str]) {
        let mut command = std::process::Command::new("git");
        command
            .arg("-C")
            .arg(root)
            .args(args)
            .env("GIT_AUTHOR_NAME", "hermes")
            .env("GIT_AUTHOR_EMAIL", "hermes@example.com")
            .env("GIT_COMMITTER_NAME", "hermes")
            .env("GIT_COMMITTER_EMAIL", "hermes@example.com")
            .stdout(std::process::Stdio::null());
        if let Some(date) = date {
            command
                .env("GIT_AUTHOR_DATE", date)
                .env("GIT_COMMITTER_DATE", date);
        }
        assert!(command.status().unwrap().success(), "git {args:?}");
    }

    /// A content repository where `c#T1` is claimed in a commit of
    /// `claimed`, then another file is committed on `last`.
    fn claimed_on(claimed: &str, last: &str) -> Repo {
        let repo = claims_base();
        std::fs::remove_dir_all(repo.root().join(".git")).unwrap();
        git(repo.root(), None, &["init", "-q"]);
        repo.write("c/tasks/T1-a.md", &work("T1", "todo", ""));
        git(repo.root(), Some("2026-01-01T12:00:00Z"), &["add", "."]);
        git(
            repo.root(),
            Some("2026-01-01T12:00:00Z"),
            &["commit", "-qm", "create"],
        );
        repo.write(
            "c/tasks/T1-a.md",
            &work("T1", "in_progress", "claimed_by: daedalus\n"),
        );
        git(
            repo.root(),
            Some(claimed),
            &["commit", "-qam", "Claim c#T1 for daedalus"],
        );
        repo.write("c/tasks/T2-a.md", &work("T2", "todo", ""));
        git(repo.root(), Some(last), &["add", "."]);
        git(repo.root(), Some(last), &["commit", "-qm", "later"]);
        repo
    }

    #[test]
    fn a_claim_older_than_the_last_commit_by_more_than_fourteen_days_is_old() {
        let repo = claimed_on("2026-03-01T12:00:00Z", "2026-03-20T12:00:00Z");
        let found = reported(&repo);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, Check::OldClaim);
        assert_eq!(found[0].1, Severity::Warning);
        assert!(found[0].2.contains("since 2026-03-01"), "{}", found[0].2);
        assert!(found[0].2.contains("19 days"), "{}", found[0].2);
        assert!(found[0].2.contains("2026-03-20"), "{}", found[0].2);
        let tree = Tree::load(repo.root()).unwrap();
        assert!(matches!(
            &diagnose(&tree, None, false)[0].remedy,
            Remedy::Human { resolutions } if resolutions[0].contains("ariane unclaim c#T1 --force")
        ));
    }

    #[test]
    fn a_claim_within_fourteen_days_of_the_last_commit_is_not_old() {
        let repo = claimed_on("2026-03-01T12:00:00Z", "2026-03-15T12:00:00Z");
        assert_eq!(checks(&repo), vec![]);
    }

    #[test]
    fn a_claim_never_committed_is_not_old() {
        let repo = claimed_on("2026-03-01T12:00:00Z", "2026-03-15T12:00:00Z");
        repo.write(
            "c/tasks/T2-a.md",
            &work("T2", "in_progress", "claimed_by: daedalus\n"),
        );
        assert_eq!(checks(&repo), vec![]);
    }

    #[test]
    fn a_dependency_on_dropped_work_is_a_warning_own_or_inherited() {
        let repo = claims_base();
        repo.write("c/tasks/T1-a.md", &work("T1", "dropped", ""))
            .write("c/tasks/T2-a.md", &work("T2", "todo", "depends_on: [T1]\n"));
        let found = reported(&repo);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, Check::DroppedDependency);
        assert_eq!(found[0].1, Severity::Warning);
        assert!(found[0].2.contains("`c#T1`"), "{}", found[0].2);
        repo.write("c/tasks/T2-a.md", &work("T2", "done", "depends_on: [T1]\n"));
        assert_eq!(checks(&repo), vec![], "closed work waits for nothing");
        repo.write(
            "c/tasks/T2-a.md",
            &work("T2", "dropped", "depends_on: [T1]\n"),
        );
        assert_eq!(checks(&repo), vec![]);
        repo.write(
            "c/stories/S1-s.md",
            &work("S1", "done", "depends_on: [T1]\n"),
        )
        .write("c/tasks/T3-a.md", &work("T3", "todo", "parent: S1\n"))
        .write("c/tasks/T4-a.md", &work("T4", "todo", "parent: S1\n"));
        let tree = Tree::load(repo.root()).unwrap();
        let found = diagnose(&tree, None, false);
        assert_eq!(
            found.len(),
            1,
            "one finding for the story's dependency: {found:?}"
        );
        assert_eq!(found[0].check, Check::DroppedDependency);
        assert_eq!(
            found[0].path.as_deref(),
            Some("tree/c/stories/S1-s.md"),
            "reported where the dependency is written"
        );
        assert!(
            found[0].message.contains("`c#T3`, `c#T4`"),
            "{}",
            found[0].message
        );
        assert!(matches!(
            &found[0].remedy,
            Remedy::Human { resolutions } if resolutions[0] == "remove `c#T1` from the `depends_on` of `c#S1`" && resolutions.len() == 3
        ));
    }

    #[test]
    fn a_dependency_on_done_or_open_work_is_not_dropped() {
        let repo = claims_base();
        repo.write("c/tasks/T1-a.md", &work("T1", "done", ""))
            .write("c/tasks/T2-a.md", &work("T2", "todo", ""))
            .write(
                "c/tasks/T3-a.md",
                &work("T3", "todo", "depends_on: [T1, T2]\n"),
            );
        assert_eq!(checks(&repo), vec![]);
    }

    #[test]
    fn work_that_waits_on_itself_is_a_cycle_of_two_or_three() {
        let repo = claims_base();
        repo.write("c/tasks/T1-a.md", &work("T1", "todo", "depends_on: [T2]\n"))
            .write("c/tasks/T2-a.md", &work("T2", "todo", "depends_on: [T1]\n"))
            .write("c/tasks/T3-a.md", &work("T3", "todo", "depends_on: [T1]\n"));
        let tree = Tree::load(repo.root()).unwrap();
        let found = diagnose(&tree, None, false);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].check, Check::DependencyCycle);
        assert_eq!(found[0].severity, Severity::Error);
        assert!(
            found[0].message.ends_with("`c#T1`, `c#T2`"),
            "{}",
            found[0].message
        );
        assert_eq!(
            found[0].remedy,
            Remedy::human([
                "remove `c#T2` from the `depends_on` of `c#T1`",
                "remove `c#T1` from the `depends_on` of `c#T2`",
            ])
        );
        let repo = claims_base();
        repo.write("c/tasks/T1-a.md", &work("T1", "todo", "depends_on: [T2]\n"))
            .write("c/tasks/T2-a.md", &work("T2", "todo", "depends_on: [T3]\n"))
            .write("c/tasks/T3-a.md", &work("T3", "todo", "depends_on: [T1]\n"));
        let found = reported(&repo);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, Check::DependencyCycle);
        assert!(
            found[0].2.ends_with("`c#T1`, `c#T2`, `c#T3`"),
            "{}",
            found[0].2
        );
    }

    #[test]
    fn a_cycle_through_the_dependencies_a_task_inherits_is_reported_where_they_are_written() {
        let repo = claims_base();
        repo.write("c/epics/E1-e.md", &work("E1", "todo", "depends_on: [T2]\n"))
            .write("c/stories/S1-s.md", &work("S1", "todo", "parent: E1\n"))
            .write("c/tasks/T1-a.md", &work("T1", "todo", "parent: S1\n"))
            .write("c/tasks/T2-a.md", &work("T2", "todo", "depends_on: [T1]\n"));
        let tree = Tree::load(repo.root()).unwrap();
        let found = diagnose(&tree, None, false);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].check, Check::DependencyCycle);
        let Remedy::Human { resolutions } = &found[0].remedy else {
            panic!("{:?}", found[0].remedy);
        };
        assert!(
            resolutions.contains(&"remove `c#T2` from the `depends_on` of `c#E1`".to_owned()),
            "{resolutions:?}"
        );
        assert!(
            resolutions.contains(&"remove `c#T1` from the `depends_on` of `c#T2`".to_owned()),
            "{resolutions:?}"
        );
    }

    #[test]
    fn a_loop_through_finished_work_is_no_cycle() {
        let repo = claims_base();
        repo.write("c/tasks/T1-a.md", &work("T1", "done", "depends_on: [T2]\n"))
            .write("c/tasks/T2-a.md", &work("T2", "todo", "depends_on: [T1]\n"));
        assert_eq!(checks(&repo), vec![]);
    }

    #[test]
    fn a_dependency_cycle_is_reported_in_the_scope_of_any_of_its_nodes_only() {
        let repo = claims_base();
        repo.write(
            "c/tasks/T1-a.md",
            &work("T1", "todo", "depends_on: [d#T1]\n"),
        )
        .write(
            "d/tasks/T1-a.md",
            "---\nariane: 3\nnode: d\nid: T1\ntitle: T1\nstatus: todo\ndepends_on: [c#T1]\n---\n",
        )
        .write(
            "e/tasks/T1-a.md",
            "---\nariane: 3\nnode: e\nid: T1\ntitle: T1\nstatus: todo\n---\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        let in_scope = |node: &str| {
            diagnose(&tree, Some(&NodePath::new(node)), false)
                .into_iter()
                .filter(|finding| finding.check == Check::DependencyCycle)
                .count()
        };
        assert_eq!(in_scope("c"), 1);
        assert_eq!(in_scope("d"), 1);
        assert_eq!(in_scope("e"), 0);
    }

    /// A node with the default workflow and two people.
    fn waiting_base() -> Repo {
        let repo = Repo::new();
        repo.write(
            "w/node.toml",
            "[people.apollo]\nname = \"Apollo\"\nmonday = 1\n\n[people.pythia]\nname = \"Pythia\"\n",
        );
        repo
    }

    fn waiting_task(status: &str, extra: &str) -> String {
        format!("---\nariane: 3\nnode: w\nid: T1\ntitle: A\nstatus: {status}\n{extra}---\n")
    }

    #[test]
    fn a_waiting_item_names_declared_people() {
        let repo = waiting_base();
        repo.write(
            "w/tasks/T1-a.md",
            &waiting_task(
                "waiting",
                "waiting_for: [apollo, pythia]\nwaiting_on: review\nwaiting_since: 2026-10-23\n",
            ),
        );
        assert_eq!(checks(&repo), vec![]);
        repo.write("w/tasks/T1-a.md", &waiting_task("waiting", ""));
        only(&repo, Check::MissingKey);
        repo.write(
            "w/tasks/T1-a.md",
            &waiting_task("waiting", "waiting_for: [apollo, nobody]\n"),
        );
        only(&repo, Check::UnknownPerson);
        repo.write(
            "w/tasks/T1-a.md",
            &waiting_task("waiting", "waiting_for: [apollo]\nwaiting_on: soon\n"),
        );
        only(&repo, Check::OutOfVocabulary);
    }

    #[test]
    fn a_proxy_table_needs_a_host_name_of_its_own() {
        let repo = base();
        repo.write(
            "a/node.toml",
            "[proxy]\nhost = \"app.local\"\nport = 3000\n",
        )
        .write(
            "b/node.toml",
            "[proxy]\nhost = \"app.local\"\nport = 3001\n",
        );
        only(&repo, Check::InvalidProxy);
        repo.write(
            "b/node.toml",
            "[proxy]\nhost = \"App Local\"\nport = 3001\n",
        );
        only(&repo, Check::InvalidProxy);
        repo.write("b/node.toml", "[proxy]\nhost = \"b.local\"\nport = 3001\n");
        assert_eq!(checks(&repo), vec![]);
    }

    /// The roles and rights of `c`'s `node.toml`.
    const ROLES: &str = "[rights.admin]\nname = \"Administrer\"\n\n[roles.dev]\nname = \"Développeur\"\nrights = [\"admin\"]\n\n[roles.\"user:rh\"]\nname = \"RH\"\n\n";

    /// A node declaring two roles and two personas, one holding each.
    fn personas_base() -> Repo {
        let repo = Repo::new();
        repo.write(
            "c/node.toml",
            &format!("[features.stories]\nroles = true\npersonas = true\n\n{ROLES}[personas.\"hermes:dev\"]\nname = \"Développeur Hermes\"\nrole = \"dev\"\n\n[personas.\"user:rh\"]\nname = \"RH\"\nrole = \"user:rh\"\n"),
        );
        repo
    }

    #[test]
    fn personas_where_the_feature_is_off_are_never_read() {
        let repo = personas_base();
        repo.write(
            "c/web/stories/S1-a.md",
            &story("personas: [\"hermes:dev\", \"user:ceo\"]\n"),
        )
        .write("c/web/node.toml", "[features.stories]\npersonas = false\n");
        only(&repo, Check::PersonasOff);
        repo.write(
            "c/node.toml",
            "[features.stories]\nroles = true\n\n[personas.\"hermes:dev\"]\nname = \"Développeur Hermes\"\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        let found: Vec<Check> = findings.iter().map(|finding| finding.check).collect();
        assert_eq!(
            found,
            [Check::UnreadPersonas, Check::PersonasOff],
            "{findings:?}"
        );
        assert!(
            findings
                .iter()
                .all(|finding| finding.severity == Severity::Warning)
        );
        assert!(
            findings[0]
                .message
                .contains("`stories.personas` is off (default)"),
            "{}",
            findings[0].message
        );
    }

    #[test]
    fn an_item_of_a_kind_switched_off_is_a_warning_unless_archived() {
        let repo = Repo::new();
        repo.write("p/node.toml", "[features]\nreflexions = false\n")
            .write(
                "p/reflexions/R1-a.md",
                "---\nariane: 3\nnode: p\nid: R1\ntitle: A\nstatus: open\n---\n",
            );
        only(&repo, Check::FeatureOff);
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        assert!(
            findings[0].message.contains("`reflexions` is off (own)"),
            "{}",
            findings[0].message
        );
        assert!(
            matches!(&findings[0].remedy, Remedy::Human { resolutions } if resolutions[0].contains("ariane node set p --feature reflexions=on"))
        );
        repo.write("p/node.toml", "[features]\nreflexions = true\n");
        assert_eq!(checks(&repo), vec![]);
        repo.write("p/node.toml", "[features]\nstories = false\n")
            .write(
                "p/archives/stories/S1-a.md",
                "---\nariane: 3\nnode: p\nid: S1\ntitle: A\nstatus: done\n---\n",
            );
        assert_eq!(checks(&repo), vec![]);
    }

    fn story(extra: &str) -> String {
        format!("---\nariane: 3\nnode: c/web\nid: S1\ntitle: A\nstatus: todo\n{extra}---\n")
    }

    #[test]
    fn a_story_names_personas_declared_above_it() {
        let repo = personas_base();
        repo.write(
            "c/web/stories/S1-a.md",
            &story("roles: [dev, \"user:rh\"]\npersonas: [\"hermes:dev\", \"user:rh\"]\n"),
        );
        assert_eq!(checks(&repo), vec![]);
        repo.write(
            "c/web/stories/S1-a.md",
            &story("roles: [dev]\npersonas: [\"hermes:dev\", \"user:ceo\"]\n"),
        );
        only(&repo, Check::UnknownPersona);
        repo.write(
            "c/web/stories/S1-a.md",
            &story("roles: [dev]\npersonas: hermes:dev\n"),
        );
        only(&repo, Check::WrongType);
    }

    #[test]
    fn a_story_names_the_role_of_each_of_its_personas() {
        let repo = personas_base();
        repo.write(
            "c/web/stories/S1-a.md",
            &story("roles: [\"user:rh\", ceo]\npersonas: [\"hermes:dev\"]\n"),
        );
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        let found: Vec<Check> = findings.iter().map(|finding| finding.check).collect();
        assert_eq!(
            found,
            [Check::UnknownRole, Check::PersonaRoleNotNamed],
            "{findings:?}"
        );
        assert!(
            matches!(&findings[1].remedy, Remedy::Human { resolutions } if resolutions[0] == "add `dev` to `roles`"),
            "{:?}",
            findings[1].remedy
        );
        repo.write("c/web/stories/S1-a.md", &story("roles: [dev]\n"));
        assert_eq!(checks(&repo), vec![]);
    }

    #[test]
    fn roles_hold_declared_rights_and_personas_a_declared_role() {
        let repo = Repo::new();
        repo.write(
            "c/node.toml",
            "[features.stories]\nroles = true\npersonas = true\n\n[roles.dev]\nname = \"Dev\"\nrights = [\"deploy\"]\n\n[personas.ana]\nname = \"Ana\"\n\n[personas.bob]\nname = \"Bob\"\nrole = \"ops\"\n",
        )
        .write("c/tasks/T1-a.md", "---\nariane: 3\nnode: c\nid: T1\ntitle: A\nstatus: todo\n---\n");
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        let found: Vec<Check> = findings.iter().map(|finding| finding.check).collect();
        assert_eq!(
            found,
            [
                Check::UnknownRight,
                Check::PersonaWithoutRole,
                Check::UnknownRole
            ],
            "{findings:?}"
        );
        assert!(
            findings
                .iter()
                .all(|finding| finding.severity == Severity::Error)
        );
        assert!(
            matches!(&findings[1].remedy, Remedy::Human { resolutions } if resolutions[0].contains("set `role = \"<role>\"` on `[personas.\"ana\"]`") && resolutions[1].contains("one of: dev")),
            "{:?}",
            findings[1].remedy
        );
    }

    #[test]
    fn roles_where_the_feature_is_off_are_never_read() {
        let repo = Repo::new();
        repo.write(
            "c/node.toml",
            &format!("[features.stories]\npersonas = true\n\n{ROLES}"),
        )
        .write(
            "c/web/stories/S1-a.md",
            &story("roles: [dev]\npersonas: [x]\n"),
        );
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        let found: Vec<Check> = findings.iter().map(|finding| finding.check).collect();
        assert_eq!(
            found,
            [Check::UnreadRoles, Check::RolesOff, Check::PersonasOff],
            "{findings:?}"
        );
        assert!(
            findings[2]
                .message
                .contains("`stories.roles` is off (default)"),
            "{}",
            findings[2].message
        );
        assert!(
            matches!(&findings[2].remedy, Remedy::Human { resolutions } if resolutions[0].contains("ariane node set c/web --feature stories.roles=on`")),
            "{:?}",
            findings[2].remedy
        );
    }

    #[test]
    fn personas_on_an_item_that_is_not_a_story_are_a_warning() {
        let repo = personas_base();
        repo.write(
            "c/web/tasks/T1-a.md",
            &story("personas: [\"hermes:dev\"]\n").replace("S1", "T1"),
        );
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].check, Check::DiscouragedKey);
        assert_eq!(findings[0].severity, Severity::Warning);
        assert!(
            findings[0].message.contains("story"),
            "{}",
            findings[0].message
        );
    }

    /// The text of a version-1 epic of node `p` with id `id`, plus `extra` header lines.
    fn epic(id: &str, extra: &str) -> String {
        format!(
            "---\nariane: 3\nnode: p\nid: {id}\ntitle: Epic\nstatus: a-faire\nmod: M\n{extra}---\n"
        )
    }

    #[test]
    fn an_epic_groups_stories_and_has_no_parent() {
        let repo = base();
        repo.write("p/epics/E1-e.md", &epic("E1", ""))
            .write("p/stories/S1-s.md", &task("p", "S1", "parent: E1\n"))
            .write(
                "p/tasks/T1-a.md",
                &task("p", "T1", "tests: [a]\nparent: S1\n"),
            );
        assert_eq!(checks(&repo), vec![]);
        repo.write("p/epics/E2-f.md", &epic("E2", "parent: E1\n"));
        only(&repo, Check::ForbiddenKey);
        repo.write("p/epics/E2-f.md", &epic("E2", "")).write(
            "p/tasks/T1-a.md",
            &task("p", "T1", "tests: [a]\nparent: E1\n"),
        );
        only(&repo, Check::ParentKind);
    }

    #[test]
    fn waiting_keys_left_after_the_wait_are_a_warning() {
        let repo = waiting_base();
        repo.write(
            "w/tasks/T1-a.md",
            &waiting_task("in_progress", "waiting_for: [apollo]\n"),
        );
        only(&repo, Check::StaleWaiting);
        let tree = Tree::load(repo.root()).unwrap();
        assert_eq!(diagnose(&tree, None, false)[0].severity, Severity::Warning);
    }

    #[test]
    fn a_closing_date_on_an_item_that_is_not_done_is_a_warning() {
        let repo = waiting_base();
        repo.write(
            "w/tasks/T1-a.md",
            &waiting_task("in_progress", "closed: 2026-11-12\n"),
        );
        only(&repo, Check::StaleClosed);
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        assert_eq!(findings[0].severity, Severity::Warning);
        repo.write(
            "w/tasks/T1-a.md",
            &waiting_task("done", "closed: 2026-11-12\n"),
        );
        let tree = Tree::load(repo.root()).unwrap();
        assert!(diagnose(&tree, None, false).is_empty());
        repo.write(
            "w/tasks/T1-a.md",
            &waiting_task("done", "closed: 12/11/2026\n"),
        );
        only(&repo, Check::OutOfVocabulary);
    }

    #[test]
    fn an_item_of_the_home_node_carries_an_empty_node() {
        let repo = Repo::new();
        repo.write(
            "reflexions/R1-r.md",
            "---\nariane: 3\nnode: ''\nid: R1\ntitle: R\nstatus: open\n---\n",
        );
        assert_eq!(checks(&repo), vec![]);
    }

    #[test]
    fn no_front_matter_needs_migrate_and_nothing_else() {
        let repo = base();
        repo.write("p/tasks/x.md", "# x\n\n- **État** : ouvert\n");
        only(&repo, Check::NoHeader);
    }

    #[test]
    fn a_front_matter_without_ariane_needs_migrate() {
        let repo = base();
        repo.write("p/tasks/x.md", "---\nnode: p\ntitre: x\n---\n");
        only(&repo, Check::NoHeader);
    }

    #[test]
    fn an_older_schema_needs_migrate() {
        let repo = base();
        repo.write("p/tasks/x.md", "---\nariane: 0\n---\n");
        only(&repo, Check::OutdatedSchema);
    }

    #[test]
    fn a_size_is_an_unquoted_integer_out_of_the_fibonacci_points() {
        let repo = base();
        repo.write("p/tasks/T1-a.md", &task("p", "T1", "size: 13\n"));
        assert!(checks(&repo).is_empty());
        for written in ["4", "M", "'5'", "XXL"] {
            repo.write(
                "p/tasks/T1-a.md",
                &task("p", "T1", &format!("size: {written}\n")),
            );
            only(&repo, Check::OutOfVocabulary);
        }
        repo.write("p/tasks/T1-a.md", &task("p", "T1", "size: M\n"));
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        assert_eq!(
            findings[0].remedy,
            Remedy::human(["write `size: 3`".to_owned()])
        );
    }

    #[test]
    fn estimates_keyed_by_the_sizes_of_version_2_are_left_to_migrate() {
        let repo = Repo::new();
        repo.write(
            "p/node.toml",
            &format!("{WORKFLOW}\n[estimates]\nM = 10\ndefault = \"S\"\n"),
        );
        let tree = Tree::load(repo.root()).unwrap();
        assert!(tree.configs.errors.is_empty(), "{:?}", tree.configs.errors);
        assert_eq!(tree.configs.pricing(&NodePath::new("p")).three, 10.0);
        let findings = diagnose(&tree, None, false);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].check, Check::LegacyEstimates);
        assert!(findings[0].message.contains("M, default"));
        assert_eq!(
            findings[0].remedy,
            Remedy::Command {
                command: "ariane migrate --node p".to_owned()
            }
        );
    }

    #[test]
    fn a_version_1_milestone_is_left_to_migrate() {
        let repo = base();
        repo.write(
            "p/tasks/T1-a.md",
            &task("p", "T1", "release: '1.0'\nmilestone: '0.3'\n")
                .replace("ariane: 3", "ariane: 1"),
        );
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].check, Check::OutdatedSchema);
        assert_eq!(
            findings[0].remedy,
            Remedy::Command {
                command: "ariane migrate --node p".to_owned()
            }
        );
    }

    #[test]
    fn a_milestone_left_on_a_version_2_item_is_an_undeclared_key() {
        let repo = base();
        repo.write("p/tasks/T1-a.md", &task("p", "T1", "milestone: '0.3'\n"));
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].check, Check::UndeclaredKey);
        assert!(findings[0].message.contains("`milestone`"));
    }

    #[test]
    fn a_newer_schema_means_the_cli_is_outdated() {
        let repo = base();
        repo.write("p/tasks/x.md", "---\nariane: 9\n---\n");
        only(&repo, Check::FutureSchema);
    }

    #[test]
    fn a_malformed_front_matter_is_reported() {
        let repo = base();
        repo.write("p/tasks/x.md", "---\n: [\n---\n");
        only(&repo, Check::MalformedHeader);
    }

    #[test]
    fn a_missing_required_core_key_is_reported() {
        let repo = base();
        repo.write(
            "p/tasks/T1-a.md",
            "---\nariane: 3\nnode: p\nid: T1\nstatus: a-faire\nmod: M\n---\n",
        );
        only(&repo, Check::MissingKey);
    }

    #[test]
    fn a_node_that_does_not_match_the_location_is_reported() {
        let repo = base();
        repo.write("p/tasks/T1-a.md", &task("q", "T1", ""));
        only(&repo, Check::NodeMismatch);
    }

    #[test]
    fn an_invalid_id_is_reported() {
        let repo = base();
        repo.write("p/tasks/x.md", &task("p", "1-bad", ""));
        only(&repo, Check::InvalidId);
    }

    #[test]
    fn a_duplicated_id_is_reported_on_each_file() {
        let repo = base();
        repo.write("p/tasks/T1-a.md", &task("p", "T1", ""))
            .write("p/tasks/T1-b.md", &task("p", "T1", ""));
        assert_eq!(checks(&repo), vec![Check::DuplicateId, Check::DuplicateId]);
    }

    #[test]
    fn a_status_outside_the_workflow_is_reported() {
        let repo = base();
        repo.write(
            "p/tasks/T1-a.md",
            &task("p", "T1", "").replace("a-faire", "todo"),
        );
        only(&repo, Check::UnknownStatus);
    }

    #[test]
    fn a_release_must_be_declared_by_the_nearest_list_on_every_kind_once_a_list_applies() {
        let repo = base();
        repo.write("p/epics/E1-e.md", &epic("E1", "release: \"2.0\"\n"))
            .write(
                "p/stories/S1-s.md",
                &task("p", "S1", "parent: E1\nrelease: \"2.0\"\n"),
            )
            .write(
                "p/tasks/T1-a.md",
                &task("p", "T1", "parent: S1\nrelease: \"0.3\"\n"),
            );
        assert_eq!(checks(&repo), vec![]);
        repo.write(
            "p/node.toml",
            &format!(
                "{WORKFLOW}\n[[release]]\nname = \"1.0\"\n\n[[release]]\nname = \"2.0\"\n\n[[release]]\nname = \"plus-tard\"\nparking = true\n"
            ),
        );
        only(&repo, Check::UnknownRelease);
        repo.write(
            "p/tasks/T1-a.md",
            &task("p", "T1", "parent: S1\nrelease: plus-tard\n"),
        )
        .write("p/epics/E1-e.md", &epic("E1", "release: \"3.0\"\n"));
        only(&repo, Check::UnknownRelease);
        repo.write("p/epics/E1-e.md", &epic("E1", ""))
            .write("p/child/node.toml", "[[release]]\nname = \"mango\"\n")
            .write(
                "p/child/tasks/T1-a.md",
                &task("p/child", "T1", "release: \"1.0\"\n"),
            );
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        assert_eq!(findings.len(), 1);
        let finding = &findings[0];
        assert_eq!(finding.check, Check::UnknownRelease);
        assert_eq!(finding.severity, Severity::Error);
        assert_eq!(finding.node, Some(NodePath::new("p/child")));
        assert!(
            finding.message.contains("tree/p/child/node.toml (mango)"),
            "{}",
            finding.message
        );
        let Remedy::Human { resolutions } = &finding.remedy else {
            panic!("a human chooses the release");
        };
        assert_eq!(resolutions[0], "set `release` to one of: mango");
        assert_eq!(resolutions.len(), 3);
    }

    #[test]
    fn a_release_list_that_does_not_parse_is_an_invalid_node_toml() {
        let repo = base();
        repo.write(
            "p/node.toml",
            &format!("{WORKFLOW}\n[[release]]\nname = \"1.0\"\n\n[[release]]\nname = \"1.0\"\n"),
        )
        .write("p/tasks/T1-a.md", &task("p", "T1", ""));
        assert!(checks(&repo).contains(&Check::InvalidNodeToml));
    }

    /// `p` declares `1.0`, `2.0` with `depends_on` and a parking `later`;
    /// `q` declares `0.1`, `r` declares nothing.
    fn dependencies(depends_on: &str) -> Repo {
        let repo = Repo::new();
        repo.write(
            "p/node.toml",
            &format!(
                "[[release]]\nname = \"1.0\"\n\n[[release]]\nname = \"2.0\"\ndepends_on = [{depends_on}]\n\n[[release]]\nname = \"later\"\nparking = true\n"
            ),
        )
        .write("q/node.toml", "[[release]]\nname = \"0.1\"\n")
        .write("r/node.toml", "description = \"R.\"\n");
        repo
    }

    #[test]
    fn a_release_may_depend_on_a_release_of_its_list_or_of_another_node() {
        let repo = dependencies("\"@1.0\", \"q@0.1\", \"p@1.0\"");
        assert_eq!(checks(&repo), Vec::<Check>::new());
    }

    #[test]
    fn a_release_dependency_on_an_unknown_node_release_or_parking_one_needs_a_human() {
        let repo = dependencies("\"nowhere@1.0\", \"q@9.9\", \"r@1.0\", \"@later\"");
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        let messages: Vec<&str> = findings
            .iter()
            .map(|finding| {
                assert_eq!(finding.check, Check::UnknownReleaseDependency);
                assert_eq!(finding.node, Some(NodePath::new("p")));
                assert_eq!(finding.path.as_deref(), Some("tree/p/node.toml"));
                finding.message.as_str()
            })
            .collect();
        assert_eq!(messages.len(), 4, "{messages:?}");
        assert!(messages[0].contains("`nowhere` is not a node"));
        assert!(
            messages[1].contains("`q`, whose list `q` plans against, declares no release `9.9`")
        );
        assert!(messages[2].contains("no release list applies to `r`"));
        assert!(messages[3].contains("a parking release"));
        assert_eq!(exit_code(&findings), 2);
        assert!(diagnose(&tree, Some(&NodePath::new("q")), false).is_empty());
    }

    #[test]
    fn a_cycle_of_releases_is_reported_once_with_its_path() {
        let repo = dependencies("\"q@0.1\"");
        repo.write(
            "q/node.toml",
            "[[release]]\nname = \"0.1\"\ndepends_on = [\"p@2.0\"]\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].check, Check::ReleaseDependencyCycle);
        assert_eq!(
            findings[0].message,
            "releases wait for each other, so none can be delivered: p@2.0 -> q@0.1 -> p@2.0"
        );
        let Remedy::Human { resolutions } = &findings[0].remedy else {
            panic!("a human breaks the cycle");
        };
        assert_eq!(
            resolutions,
            &[
                "remove `q@0.1` from the `depends_on` of `p@2.0`",
                "remove `p@2.0` from the `depends_on` of `q@0.1`",
            ]
        );
        assert_eq!(exit_code(&findings), 2);
        let scoped = diagnose(&tree, Some(&NodePath::new("q")), false);
        assert_eq!(scoped.len(), 1);
        let itself = dependencies("\"@2.0\"");
        assert_eq!(checks(&itself), [Check::ReleaseDependencyCycle]);
    }

    #[test]
    fn a_release_dependency_without_an_at_sign_is_an_invalid_node_toml() {
        assert_eq!(checks(&dependencies("\"1.0\"")), [Check::InvalidNodeToml]);
        assert_eq!(checks(&dependencies("\"q@\"")), [Check::InvalidNodeToml]);
    }

    #[test]
    fn a_stage_unknown_or_outside_in_progress_is_an_invalid_node_toml() {
        for (category, stage) in [("in_progress", "review"), ("todo", "testing")] {
            let repo = base();
            repo.write(
                "p/node.toml",
                &format!("{WORKFLOW}\n[[workflow]]\nid = \"a-tester\"\nlabel = \"À tester\"\ncategory = \"{category}\"\nstage = \"{stage}\"\n"),
            )
            .write("p/tasks/T1-a.md", &task("p", "T1", ""));
            let tree = Tree::load(repo.root()).unwrap();
            let findings = diagnose(&tree, None, false);
            let invalid = findings
                .iter()
                .find(|finding| finding.check == Check::InvalidNodeToml)
                .unwrap_or_else(|| panic!("{category} {stage}"));
            assert_eq!(invalid.severity, Severity::Error);
        }
        let repo = base();
        repo.write(
            "p/node.toml",
            &format!("{WORKFLOW}\n[[workflow]]\nid = \"a-tester\"\nlabel = \"À tester\"\ncategory = \"in_progress\"\nstage = \"testing\"\n"),
        )
        .write("p/tasks/T1-a.md", &task("p", "T1", ""));
        assert_eq!(checks(&repo), vec![]);
    }

    #[test]
    fn an_unknown_key_in_a_workflow_entry_or_a_field_declaration_is_an_invalid_node_toml() {
        for table in [
            "[[workflow]]\nid = \"a-tester\"\nlabel = \"À tester\"\ncategory = \"in_progress\"\nstge = \"testing\"\n",
            "[fields.audit]\ntype = \"string\"\nrequierd = true\n",
        ] {
            let repo = base();
            repo.write("p/node.toml", &format!("{WORKFLOW}\n{table}"))
                .write("p/tasks/T1-a.md", &task("p", "T1", ""));
            let tree = Tree::load(repo.root()).unwrap();
            let findings = diagnose(&tree, None, false);
            let invalid = findings
                .iter()
                .find(|finding| finding.check == Check::InvalidNodeToml)
                .unwrap_or_else(|| panic!("{table}"));
            assert_eq!(invalid.severity, Severity::Error);
            assert!(
                invalid.message.contains("unknown field"),
                "{}",
                invalid.message
            );
        }
    }

    #[test]
    fn an_invalid_estimates_table_is_an_invalid_node_toml() {
        for table in [
            "[estimates]\nXXL = 96\n",
            "[estimates]\n3 = 0\n",
            "[estimates]\ndefault = \"XXL\"\n",
            "[estimates]\ntest_ratio = -1\n",
            "[estimates]\ntester = \"qa\"\n",
        ] {
            let repo = base();
            repo.write("p/node.toml", &format!("{WORKFLOW}\n{table}"))
                .write("p/tasks/T1-a.md", &task("p", "T1", ""));
            let tree = Tree::load(repo.root()).unwrap();
            let findings = diagnose(&tree, None, false);
            let invalid = findings
                .iter()
                .find(|finding| finding.check == Check::InvalidNodeToml)
                .unwrap_or_else(|| panic!("{table}"));
            assert_eq!(invalid.severity, Severity::Error);
        }
        let repo = base();
        repo.write(
            "p/node.toml",
            &format!("{WORKFLOW}\n[estimates]\n3 = 8\ndefault = \"2\"\ntest_ratio = 0\ntester = \"others\"\n"),
        )
        .write("p/tasks/T1-a.md", &task("p", "T1", ""));
        assert_eq!(checks(&repo), vec![]);
    }

    #[test]
    fn a_reflexion_only_accepts_open_or_settled() {
        let repo = base();
        repo.write(
            "p/reflexions/R1-r.md",
            "---\nariane: 3\nnode: p\nid: R1\ntitle: R\nstatus: a-faire\nmod: M\n---\n",
        );
        only(&repo, Check::UnknownStatus);
    }

    /// A node declaring one person, for questions to be asked to.
    fn question_base() -> Repo {
        let repo = Repo::new();
        repo.write("p/node.toml", "[people.slashome]\nname = \"slashome\"\n");
        repo
    }

    /// The text of a question of node `p` with `id`, `status` and extra header lines.
    fn question(id: &str, status: &str, extra: &str) -> String {
        format!(
            "---\nariane: 3\nnode: p\nid: {id}\ntitle: Title {id}\nstatus: {status}\nasked_to: [slashome]\n{extra}---\n# {id}\n"
        )
    }

    /// The text of a task or a story of node `p` with `id`, on the default
    /// workflow, with extra header lines; for use alongside `question_base`,
    /// which declares no custom workflow or fields.
    fn work_item(id: &str, extra: &str) -> String {
        format!(
            "---\nariane: 3\nnode: p\nid: {id}\ntitle: Title {id}\nstatus: todo\n{extra}---\n# {id}\n"
        )
    }

    #[test]
    fn a_conforming_question_with_options_and_an_answer_is_healthy() {
        let repo = question_base();
        repo.write(
            "p/questions/Q1-q.md",
            &question(
                "Q1",
                "answered",
                "options:\n  - id: uuid\n    label: UUID v7\n    summary: Triable.\n  - id: hash\n    label: Hash\nrecommended: uuid\nanswer: uuid\nanswered: 2026-11-26\noutcome: [T1]\ncreated: 2026-11-26\n",
            ),
        )
        .write("p/tasks/T1-a.md", &work_item("T1", ""));
        assert_eq!(checks(&repo), vec![]);
    }

    #[test]
    fn a_question_only_accepts_open_answered_or_dropped() {
        let repo = question_base();
        repo.write("p/questions/Q1-q.md", &question("Q1", "todo", ""));
        only(&repo, Check::UnknownStatus);
    }

    #[test]
    fn a_question_without_asked_to_is_missing_a_key() {
        let repo = question_base();
        repo.write(
            "p/questions/Q1-q.md",
            "---\nariane: 3\nnode: p\nid: Q1\ntitle: Q\nstatus: open\n---\n",
        );
        only(&repo, Check::MissingKey);
    }

    #[test]
    fn an_undeclared_asked_to_or_asked_by_handle_is_an_unknown_person() {
        let repo = question_base();
        repo.write(
            "p/questions/Q1-q.md",
            &question("Q1", "open", "asked_by: nobody\n")
                .replace("[slashome]", "[slashome, nobody]"),
        );
        assert_eq!(checks(&repo), vec![Check::UnknownPerson; 2]);
        let repo = question_base();
        repo.write(
            "p/questions/Q1-q.md",
            &question("Q1", "open", "asked_by: agent\n"),
        );
        assert_eq!(checks(&repo), vec![]);
    }

    #[test]
    fn an_answered_question_must_carry_its_answer_and_date() {
        let repo = question_base();
        repo.write("p/questions/Q1-q.md", &question("Q1", "answered", ""));
        only(&repo, Check::QuestionAnswerState);
        let repo = question_base();
        repo.write(
            "p/questions/Q1-q.md",
            &question("Q1", "open", "answer: yes\nanswered: 2026-11-26\n"),
        );
        only(&repo, Check::QuestionAnswerState);
        let repo = question_base();
        repo.write(
            "p/questions/Q1-q.md",
            &question("Q1", "open", "outcome: [T1]\n"),
        )
        .write("p/tasks/T1-a.md", &work_item("T1", ""));
        only(&repo, Check::QuestionAnswerState);
    }

    #[test]
    fn options_are_well_formed_ids_unique_and_recommended_or_answer_name_one() {
        let repo = question_base();
        repo.write(
            "p/questions/Q1-q.md",
            &question("Q1", "open", "options:\n  - label: Missing id\n"),
        );
        only(&repo, Check::InvalidOption);
        let repo = question_base();
        repo.write(
            "p/questions/Q1-q.md",
            &question("Q1", "open", "options:\n  - id: a\n"),
        );
        only(&repo, Check::InvalidOption);
        let repo = question_base();
        repo.write(
            "p/questions/Q1-q.md",
            &question("Q1", "open", "options:\n  - id: Bad-ID\n    label: X\n"),
        );
        only(&repo, Check::InvalidOption);
        let repo = question_base();
        repo.write(
            "p/questions/Q1-q.md",
            &question(
                "Q1",
                "open",
                "options:\n  - id: a\n    label: A\n  - id: a\n    label: Again\n",
            ),
        );
        only(&repo, Check::InvalidOption);
        let repo = question_base();
        repo.write(
            "p/questions/Q1-q.md",
            &question(
                "Q1",
                "open",
                "options:\n  - id: a\n    label: A\n    extra: nope\n",
            ),
        );
        only(&repo, Check::InvalidOption);
        let repo = question_base();
        repo.write(
            "p/questions/Q1-q.md",
            &question("Q1", "open", "recommended: a\n"),
        );
        only(&repo, Check::InvalidOption);
        let repo = question_base();
        repo.write(
            "p/questions/Q1-q.md",
            &question(
                "Q1",
                "open",
                "options:\n  - id: a\n    label: A\nrecommended: b\n",
            ),
        );
        only(&repo, Check::InvalidOption);
        let repo = question_base();
        repo.write(
            "p/questions/Q1-q.md",
            &question(
                "Q1",
                "answered",
                "options:\n  - id: a\n    label: A\nanswer: b\nanswered: 2026-11-26\n",
            ),
        );
        only(&repo, Check::InvalidOption);
    }

    #[test]
    fn work_and_waiting_keys_on_a_question_are_discouraged_and_question_keys_elsewhere_too() {
        let repo = question_base();
        repo.write("p/questions/Q1-q.md", &question("Q1", "open", "size: 3\n"));
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].check, Check::DiscouragedKey);
        assert_eq!(findings[0].severity, Severity::Warning);
        let repo = question_base();
        repo.write(
            "p/tasks/T1-a.md",
            &work_item("T1", "asked_to: [slashome]\n"),
        );
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].check, Check::DiscouragedKey);
        assert_eq!(findings[0].severity, Severity::Warning);
    }

    #[test]
    fn a_questions_parent_is_a_story_or_an_epic_and_nothing_names_a_question_as_parent() {
        let repo = question_base();
        repo.write("p/stories/S1-s.md", &work_item("S1", "")).write(
            "p/questions/Q1-q.md",
            &question("Q1", "open", "parent: S1\n"),
        );
        assert_eq!(checks(&repo), vec![]);
        let repo = question_base();
        repo.write("p/tasks/T1-a.md", &work_item("T1", "")).write(
            "p/questions/Q1-q.md",
            &question("Q1", "open", "parent: T1\n"),
        );
        only(&repo, Check::ParentKind);
        let repo = question_base();
        repo.write("p/questions/Q1-q.md", &question("Q1", "open", ""))
            .write("p/tasks/T1-a.md", &work_item("T1", "parent: Q1\n"));
        only(&repo, Check::ParentKind);
    }

    #[test]
    fn an_open_question_in_archives_is_reported_but_answered_or_dropped_may_archive() {
        let repo = question_base();
        repo.write("p/archives/questions/Q1-q.md", &question("Q1", "open", ""));
        only(&repo, Check::OpenInArchives);
        let repo = question_base();
        repo.write(
            "p/archives/questions/Q1-q.md",
            &question("Q1", "answered", "answer: yes\nanswered: 2026-11-26\n"),
        )
        .write(
            "p/archives/questions/Q2-q.md",
            &question("Q2", "dropped", ""),
        );
        assert_eq!(checks(&repo), vec![]);
    }

    #[test]
    fn a_file_name_must_begin_with_the_id_and_a_slug() {
        let repo = base();
        repo.write("p/tasks/T1-a.md", &task("p", "T1", ""));
        assert_eq!(checks(&repo), vec![]);
        repo.write("p/tasks/alleger-la-doc.md", &task("p", "T2", ""));
        only(&repo, Check::FileName);
        let tree = Tree::load(repo.root()).unwrap();
        let finding = diagnose(&tree, None, false).remove(0);
        assert_eq!(finding.severity, Severity::Error);
        assert_eq!(
            finding.remedy,
            Remedy::Command {
                command: "ariane fix --node p".to_owned()
            }
        );
    }

    #[test]
    fn an_item_of_the_former_backlog_directory_is_a_task_to_move() {
        let repo = base();
        repo.write("p/backlog/T1-a.md", &task("p", "T1", ""));
        only(&repo, Check::LegacyDirectory);
        let tree = Tree::load(repo.root()).unwrap();
        let finding = diagnose(&tree, None, false).remove(0);
        assert_eq!(finding.severity, Severity::Error);
        assert_eq!(
            finding.remedy,
            Remedy::Command {
                command: "ariane fix --node p".to_owned()
            }
        );
        repo.write("p/archives/backlog/x.md", "# x\n");
        assert_eq!(
            checks(&repo),
            vec![
                Check::LegacyDirectory,
                Check::NoHeader,
                Check::LegacyDirectory
            ]
        );
    }

    #[test]
    fn a_file_named_by_its_bare_id_or_another_id_is_reported() {
        let repo = base();
        repo.write("p/tasks/T1.md", &task("p", "T1", ""));
        only(&repo, Check::FileName);
        let tree = Tree::load(repo.root()).unwrap();
        assert!(!diagnose(&tree, None, false)[0].remedy.is_command());
        let repo = base();
        repo.write("p/tasks/T10-a.md", &task("p", "T1", ""));
        only(&repo, Check::FileName);
    }

    #[test]
    fn a_reflexion_on_trial_is_live_but_not_closed() {
        let repo = base();
        let reflexion = "---\nariane: 3\nnode: p\nid: R1\ntitle: R\nstatus: trial\nmod: M\n---\n";
        repo.write("p/reflexions/R1-r.md", reflexion);
        assert_eq!(checks(&repo), vec![]);
        repo.write(
            "p/archives/reflexions/R2-r.md",
            &reflexion.replace("R1", "R2"),
        );
        only(&repo, Check::OpenInArchives);
    }

    #[test]
    fn core_keys_of_the_wrong_type_are_reported() {
        let repo = base();
        repo.write(
            "p/tasks/T1-a.md",
            &task(
                "p",
                "T1",
                "release: 1.0\nrefs: ADR-0008\nexternal: [Monday 12]\n",
            ),
        );
        assert_eq!(checks(&repo), vec![Check::WrongType; 3]);
    }

    #[test]
    fn a_status_on_a_ressource_is_reported() {
        let repo = base();
        repo.write(
            "p/ressources/S1-s.md",
            "---\nariane: 3\nnode: p\nid: S1\ntitle: S\nstatus: open\nmod: M\n---\n",
        );
        only(&repo, Check::ForbiddenKey);
    }

    #[test]
    fn an_open_item_in_archives_is_reported() {
        let repo = base();
        repo.write("p/archives/tasks/T1-a.md", &task("p", "T1", ""))
            .write(
                "p/archives/reflexions/R1-r.md",
                "---\nariane: 3\nnode: p\nid: R1\ntitle: R\nstatus: open\nmod: M\n---\n",
            );
        assert_eq!(
            checks(&repo),
            vec![Check::OpenInArchives, Check::OpenInArchives]
        );
    }

    #[test]
    fn a_dangling_reference_is_reported() {
        let repo = base();
        repo.write(
            "p/tasks/T1-a.md",
            &task("p", "T1", "parent: T9\ndepends_on: [q#T1]\n"),
        );
        assert_eq!(
            checks(&repo),
            vec![Check::DanglingReference, Check::DanglingReference]
        );
    }

    #[test]
    fn values_outside_their_vocabulary_or_format_are_reported() {
        let repo = base();
        repo.write(
            "p/tasks/T1-a.md",
            &task(
                "p",
                "T1",
                "size: XXL\nimpact: huge\npriority: 🔴\ncreated: 17/08/2026\n",
            ),
        );
        assert_eq!(checks(&repo), vec![Check::OutOfVocabulary; 4]);
    }

    #[test]
    fn a_rank_that_is_not_an_integer_is_reported() {
        let repo = base();
        repo.write("p/tasks/T1-a.md", &task("p", "T1", "rank: first\n"))
            .write("p/tasks/T2-b.md", &task("p", "T2", "rank: -1500\n"));
        only(&repo, Check::WrongType);
    }

    #[test]
    fn a_custom_key_of_the_wrong_type_is_reported() {
        let repo = base();
        repo.write(
            "p/tasks/T1-a.md",
            &task("p", "T1", "tests: one\ntype: design\n"),
        );
        assert_eq!(checks(&repo), vec![Check::WrongType, Check::WrongType]);
    }

    #[test]
    fn a_required_custom_key_missing_is_reported() {
        let repo = base();
        repo.write(
            "p/tasks/T1-a.md",
            &task("p", "T1", "").replace("mod: M\n", ""),
        );
        only(&repo, Check::MissingKey);
    }

    #[test]
    fn an_undeclared_custom_key_is_a_warning() {
        let repo = base();
        repo.write("p/tasks/T1-a.md", &task("p", "T1", "owner: me\n"));
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].check, Check::UndeclaredKey);
        assert_eq!(findings[0].severity, Severity::Warning);
        assert_eq!(exit_code(&findings), 0);
        assert_eq!(exit_code(&diagnose(&tree, None, true)), 2);
    }

    /// The calendar findings of `repo`, with `personal` as the personal repository.
    fn calendar_findings(
        repo: &Repo,
        personal: &std::path::Path,
        scope: Option<&str>,
    ) -> Vec<Finding> {
        let tree = Tree::load(repo.root()).unwrap();
        let scope = scope.map(NodePath::new);
        let mut found = Vec::new();
        let personal = personal.canonicalize().unwrap();
        check::calendar(&tree, scope.as_ref(), &personal, &mut found);
        found
    }

    #[test]
    fn the_personal_calendar_is_checked_and_a_missing_one_is_fine() {
        let repo = base();
        assert_eq!(calendar_findings(&repo, repo.root(), None), vec![]);
        std::fs::write(
            repo.root().join("calendar.toml"),
            "version = 1\ntimezone = \"Europe/Paris\"\n\n[node.\"p\"]\nblocks = [{ days = \"mon-fri\", from = \"09:00\", to = \"18:00\" }]\n\n[node.\"q\"]\nfocus = 2\nblocks = [{ days = \"fri\", from = \"17:00\", to = \"19:00\" }]\n\n[node.\"p/r\"]\n",
        )
        .unwrap();
        let found = calendar_findings(&repo, repo.root(), None);
        let checks: Vec<(Check, Severity)> = found
            .iter()
            .map(|finding| (finding.check, finding.severity))
            .collect();
        assert_eq!(
            checks,
            [
                (Check::UnknownCalendarNode, Severity::Warning),
                (Check::UnusedCalendarNode, Severity::Warning),
                (Check::UnknownCalendarNode, Severity::Warning),
                (Check::InvalidCalendar, Severity::Error),
                (Check::CalendarOverlap, Severity::Error),
            ]
        );
        assert!(
            found
                .iter()
                .all(|finding| finding.path.as_deref() == Some("calendar.toml"))
        );
        assert_eq!(exit_code(&found), 2);
        let scoped: Vec<Check> = calendar_findings(&repo, repo.root(), Some("q"))
            .into_iter()
            .map(|finding| finding.check)
            .collect();
        assert_eq!(
            scoped,
            [
                Check::UnknownCalendarNode,
                Check::InvalidCalendar,
                Check::CalendarOverlap
            ]
        );
    }

    #[test]
    fn an_overlap_is_reported_once_and_in_the_scope_of_either_of_its_nodes() {
        let repo = Repo::new();
        repo.write("a/node.toml", "")
            .write("a/b/node.toml", "")
            .write("c/node.toml", "")
            .write("d/node.toml", "");
        std::fs::write(
            repo.root().join("calendar.toml"),
            "version = 1\ntimezone = \"Europe/Paris\"\n\n[node.\"a/b\"]\nblocks = [{ days = \"mon\", from = \"09:00\", to = \"12:00\" }]\n\n[node.\"c\"]\nblocks = [{ days = \"mon\", from = \"11:00\", to = \"13:00\" }]\n\n[node.\"d\"]\nblocks = [{ days = \"mon\", from = \"13:00\", to = \"14:00\" }]\n",
        )
        .unwrap();
        let overlaps = |scope: Option<&str>| {
            calendar_findings(&repo, repo.root(), scope)
                .into_iter()
                .filter(|finding| finding.check == Check::CalendarOverlap)
                .count()
        };
        assert_eq!(overlaps(None), 1);
        assert_eq!(overlaps(Some("a/b")), 1);
        assert_eq!(overlaps(Some("a")), 1);
        assert_eq!(overlaps(Some("c")), 1);
        assert_eq!(overlaps(Some("d")), 0);
    }

    #[test]
    fn an_unknown_calendar_node_is_a_warning_whose_blocks_still_overlap() {
        let repo = base();
        std::fs::write(
            repo.root().join("calendar.toml"),
            "version = 1\ntimezone = \"Europe/Paris\"\n\n[node.\"p\"]\nblocks = [{ days = \"tue\", from = \"09:00\", to = \"12:00\" }]\n\n[node.\"renamed\"]\nblocks = [{ days = \"tue\", from = \"10:00\", to = \"11:00\" }]\n",
        )
        .unwrap();
        let found = calendar_findings(&repo, repo.root(), None);
        let checks: Vec<(Check, Severity)> = found
            .iter()
            .map(|finding| (finding.check, finding.severity))
            .collect();
        assert_eq!(
            checks,
            [
                (Check::UnknownCalendarNode, Severity::Warning),
                (Check::CalendarOverlap, Severity::Error),
            ]
        );
        assert!(
            found[0].message.contains("renamed or moved"),
            "{}",
            found[0].message
        );
        assert_eq!(
            calendar_findings(&repo, repo.root(), Some("p")).len(),
            1,
            "the overlap, in the scope of p"
        );
    }

    #[test]
    fn a_calendar_outside_the_personal_repository_is_reported_and_never_read() {
        let personal = Repo::new();
        let team = base();
        std::fs::write(team.root().join("calendar.toml"), "not toml at all [").unwrap();
        let found = calendar_findings(&team, personal.root(), None);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].check, found[0].severity),
            (Check::ForeignCalendar, Severity::Warning)
        );
        assert_eq!(calendar_findings(&team, personal.root(), Some("p")), vec![]);
    }

    #[test]
    fn an_invalid_node_toml_is_reported() {
        let repo = Repo::new();
        repo.write("q/node.toml", "[[workflow]]\nid = 3\n").write(
            "q/tasks/T1-a.md",
            &task("q", "T1", "").replace("a-faire", "todo"),
        );
        let found = checks(&repo);
        assert!(found.contains(&Check::InvalidNodeToml));
    }

    #[test]
    fn a_node_needs_no_index_and_a_leftover_one_is_a_warning() {
        let repo = base();
        repo.write("p/tasks/T1-a.md", &task("p", "T1", "tests: [a]\n"));
        assert_eq!(checks(&repo), vec![]);
        repo.write("p/INDEX.md", "# p\n\nWhy T1 comes first.\n");
        let tree = Tree::load(repo.root()).unwrap();
        let findings = diagnose(&tree, None, false);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].check, Check::LeftoverIndex);
        assert_eq!(findings[0].severity, Severity::Warning);
        assert_eq!(findings[0].path.as_deref(), Some("tree/p/INDEX.md"));
        assert!(
            matches!(&findings[0].remedy, Remedy::Human { resolutions } if resolutions.iter().all(|resolution| resolution.contains("INDEX.md")))
        );
        assert_eq!(exit_code(&findings), 0);
    }

    #[test]
    fn exit_code_is_one_when_every_error_is_repaired_by_migrate() {
        let repo = base();
        repo.write("p/tasks/a.md", "# a\n")
            .write("p/tasks/b.md", "---\nariane: 0\n---\n");
        let tree = Tree::load(repo.root()).unwrap();
        assert_eq!(exit_code(&diagnose(&tree, None, false)), 1);
    }

    #[test]
    fn exit_code_is_two_when_a_human_decision_is_needed() {
        let repo = base();
        repo.write("p/tasks/a.md", "# a\n")
            .write("p/tasks/T1-a.md", &task("q", "T1", ""));
        let tree = Tree::load(repo.root()).unwrap();
        assert_eq!(exit_code(&diagnose(&tree, None, false)), 2);
    }

    #[test]
    fn the_scope_limits_the_diagnosis_to_a_node_and_its_descendants() {
        let repo = base();
        repo.write("p/tasks/a.md", "# a\n")
            .write("p/child/tasks/b.md", "# b\n")
            .write("r/tasks/c.md", "# c\n");
        let tree = Tree::load(repo.root()).unwrap();
        let scoped = diagnose(&tree, Some(&NodePath::new("p")), false);
        let nodes: Vec<_> = scoped
            .iter()
            .map(|finding| finding.node.as_ref().unwrap().as_str().to_owned())
            .collect();
        assert_eq!(nodes, vec!["p/child", "p"]);
    }

    #[test]
    fn every_human_remedy_enumerates_at_least_one_resolution() {
        let repo = base();
        repo.write(
            "p/tasks/T1-a.md",
            &task("q", "1x", "size: XXL\nowner: me\nparent: T9\n"),
        );
        let tree = Tree::load(repo.root()).unwrap();
        for finding in diagnose(&tree, None, false) {
            if let Remedy::Human { resolutions } = &finding.remedy {
                assert!(!resolutions.is_empty(), "{finding:?}");
            }
        }
    }
}
