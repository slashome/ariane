//! Command-line interface of `ariane`, declared with `clap`'s derive macros.
//!
//! Each struct below becomes a parser: `#[derive(Parser)]` for the top-level
//! command, `#[derive(Subcommand)]` for the list of commands and `#[derive(Args)]`
//! for the arguments of one command. The `about` and `help` attributes are the
//! texts shown by `ariane --help`; they are set explicitly so that the rustdoc on
//! these items never leaks into the help output.
//!
//! Struct fields carry no rustdoc of their own, and each struct keeps a
//! one-paragraph doc: on a `clap` item, a field doc or a multi-paragraph doc
//! becomes help text. `repo` is the content repository given by `--repo` or
//! `ARIANE_REPO`; `global = true` makes it accepted after any command, and
//! `None` means "discover it from the current directory".

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

use crate::item::Kind;

/// The whole command line: the global `repo` option and the chosen command.
#[derive(Parser)]
#[command(
    name = "ariane",
    version,
    about = "Ariadne's thread through your projects",
    arg_required_else_help = true
)]
pub struct Cli {
    #[arg(long, global = true, env = "ARIANE_REPO")]
    pub repo: Option<PathBuf>,

    #[arg(
        long = "as",
        global = true,
        value_name = "CLAIMANT",
        help = "Who is calling, for the commands that name a holder: `agent:<session>`, `agent:<session>/<agent>` or a handle; the Claude Code hook adds it, `ARIANE_CLAIMANT` or the `owner` of config.toml otherwise"
    )]
    pub claimant: Option<String>,

    #[command(subcommand)]
    pub command: Command,
}

/// The commands `ariane` understands.
#[derive(Subcommand)]
pub enum Command {
    #[command(about = "List the items of the tree")]
    Tasks(TasksArgs),
    #[command(
        about = "Find items by id, reference, title or body, ignoring case and accents, best first"
    )]
    Search(SearchArgs),
    #[command(about = "Show one item: its header, its body, its parent, children and dependencies")]
    Show(ShowArgs),
    #[command(
        about = "List the questions of a node or the tree, open first, with whom they are asked to and what they block"
    )]
    Questions(QuestionsArgs),
    #[command(
        about = "Create a question: its options, its recommendation, whom it is asked to, and what it blocks"
    )]
    Ask(AskArgs),
    #[command(
        about = "Create a task, a story, an epic, a reflexion or a ressource: next id, file name, created and history written, checked as doctor checks it; never commits"
    )]
    New(NewArgs),
    #[command(
        about = "Change keys of an item's header: `key=value`, `key+=entry`, `key-=entry`, `key=` to remove; checked as doctor checks it; never commits"
    )]
    Set(SetArgs),
    #[command(
        about = "Write an item's body: append a block, add one under a `##` section, or replace it; checked as doctor checks it; never commits"
    )]
    Body(BodyArgs),
    #[command(
        about = "Record the answer to a question (or drop it), then offer to plan the tasks it leads to"
    )]
    Answer(AnswerArgs),
    #[command(
        about = "Place an item in the manual order of its node and kind, by writing its rank"
    )]
    Rank(RankArgs),
    #[command(
        about = "Attach the current agent to an item for 12 hours: the branches and pull requests tied to it go there"
    )]
    Focus(FocusArgs),
    #[command(
        about = "Claim a task for whoever is calling: commit and push its header, then focus on it; refused with the reason when it cannot be taken"
    )]
    Claim(ClaimArgs),
    #[command(
        about = "The first available task of a node in the forecast's order; `--claim` claims it, moving on when someone took it first"
    )]
    Next(NextArgs),
    #[command(
        about = "Release a claim: yours, or anyone's with `--force`; commits and pushes the task's header"
    )]
    Unclaim(UnclaimArgs),
    #[command(
        about = "Change an item's status in one gesture: closing date, holder, waiting keys, the question a drop asks of its dependents, then its tracker; or rename or remove a status of a workflow"
    )]
    Status(StatusArgs),
    #[command(
        about = "Record in each item the pull requests that name it (monday id or <node>#<id>), from GitHub"
    )]
    Links(LinksArgs),
    #[command(about = "Run as an agent hook, reading the event on standard input")]
    Hook(HookArgs),
    #[command(
        about = "Who is calling: the agent or the person a claim would name, and where it comes from"
    )]
    Whoami(WhoamiArgs),
    #[command(about = "Store a tracker's API token, one per account, in secrets.toml")]
    Connect(ConnectArgs),
    #[command(
        about = "The people items may wait for: list, add, change, rename (items rewritten), remove"
    )]
    People(PeopleArgs),
    #[command(
        about = "Send the items' statuses to their tracker (monday), refusing to guess on conflicts"
    )]
    Sync(SyncArgs),
    #[command(
        about = "Check every item and node against the specification, without writing anything"
    )]
    Doctor(DoctorArgs),
    #[command(
        about = "Bring items, and the [estimates], personas and roles of node.toml files, to the current schema version"
    )]
    Migrate(MigrateArgs),
    #[command(
        about = "Apply the repairs doctor names: item files named after their id, links kept"
    )]
    Fix(FixArgs),
    #[command(about = "Print the item header schema")]
    Schema(SchemaArgs),
    #[command(
        about = "Serve the web interface on 127.0.0.1, and open the front door of `ariane proxy`"
    )]
    Serve(ServeArgs),
    #[command(
        about = "Try Ariane on a fictional content repository, served from a temporary directory removed on exit"
    )]
    Demo(DemoArgs),
    #[command(
        about = "Fast-forward the content repository to its upstream, never creating a commit"
    )]
    Pull,
    #[command(
        about = "Reach the interface and the projects' dev servers by name, such as http://ariane.local"
    )]
    Proxy(ProxyArgs),
    #[command(about = "Create, read and change the configuration file")]
    Config(ConfigArgs),
    #[command(
        about = "Read and change the settings versioned with the content: theme, dashboard pins"
    )]
    Settings(SettingsArgs),
    #[command(
        about = "The personal work calendar: the blocks, focus and days off a node works on; edit, set or unset it"
    )]
    Calendar(CalendarArgs),
    #[command(
        about = "When each release should be delivered: the forecast of a node, with its warnings"
    )]
    Roadmap(RoadmapArgs),
    #[command(
        about = "Declare, order, rename and remove a node's releases, and plan items in them"
    )]
    Release(ReleaseArgs),
    #[command(
        about = "What sizes cost on a node and where each value comes from; set or unset a key of its [estimates]"
    )]
    Estimates(EstimatesArgs),
    #[command(
        about = "A node's description, features and what it inherits; set its description or a feature"
    )]
    Node(NodeArgs),
    #[command(about = "Keep `ariane serve` running in the background (launchd, systemd)")]
    Service(ServiceArgs),
}

/// Arguments of `ariane tasks`: an optional node scope, whether to include
/// archived items, the kinds to keep, whether to add bodies and dates, and
/// `json` to print JSON instead of a table.
#[derive(Args)]
pub struct TasksArgs {
    #[arg(
        long,
        help = "Only the items of this node and its descendants (default: the node of the current directory)"
    )]
    pub node: Option<String>,

    #[arg(
        long,
        conflicts_with = "node",
        help = "Cover the whole tree, wherever the command runs"
    )]
    pub all: bool,

    #[arg(long, help = "Include archived items")]
    pub archived: bool,

    #[arg(
        long,
        value_enum,
        value_delimiter = ',',
        help = "Only items of these kinds, such as `task,story` (default: every kind)"
    )]
    pub kind: Vec<Kind>,

    #[arg(long, help = "Add each item's Markdown body to the JSON rows")]
    pub body: bool,

    #[arg(
        long,
        help = "Add the date of each item's latest commit (`updated`) and, for a finished item without `closed`, its closing date approximated from git (`closed_approx`)"
    )]
    pub dates: bool,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane search`: the words to find, an optional node scope,
/// the kinds to keep, whether to include archived items, and `json` to print
/// the results as JSON.
#[derive(Args)]
pub struct SearchArgs {
    #[arg(
        required = true,
        help = "The words to find; an item must hold every one of them"
    )]
    pub text: Vec<String>,

    #[arg(
        long,
        help = "Only the items of this node and its descendants (default: the node of the current directory)"
    )]
    pub node: Option<String>,

    #[arg(
        long,
        conflicts_with = "node",
        help = "Cover the whole tree, wherever the command runs"
    )]
    pub all: bool,

    #[arg(long, help = "Include archived items")]
    pub archived: bool,

    #[arg(
        long,
        value_enum,
        value_delimiter = ',',
        help = "Only items of these kinds, such as `task,story` (default: every kind)"
    )]
    pub kind: Vec<Kind>,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane show`: the item reference, and `json` to print the
/// header, body and relations as JSON.
#[derive(Args)]
pub struct ShowArgs {
    #[arg(help = "The item: `<node>#<id>`, or a bare id within the node of the current directory")]
    pub reference: String,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane questions`: a node, or none for the current
/// directory's, `--all` for the whole tree, filters, and `json` for JSON.
#[derive(Args)]
pub struct QuestionsArgs {
    #[arg(help = "The node to list (default: the node of the current directory)")]
    pub node: Option<String>,

    #[arg(
        long,
        conflicts_with = "node",
        help = "Cover the whole tree, wherever the command runs"
    )]
    pub all: bool,

    #[arg(
        long = "asked-to",
        value_name = "HANDLE",
        help = "Only the questions asked to this handle"
    )]
    pub asked_to: Option<String>,

    #[arg(
        long,
        help = "Only questions of this status: open, answered or dropped"
    )]
    pub status: Option<String>,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane new`: the node, the kind and the title of the item
/// to create, and the header keys it starts with.
#[derive(Args)]
pub struct NewArgs {
    #[arg(help = "The node to create the item in, `.` for the home node")]
    pub node: String,

    #[arg(
        value_enum,
        help = "task, story, epic, reflexion or ressource; a question is created with `ariane ask`"
    )]
    pub kind: Kind,

    pub title: String,

    #[arg(
        long,
        help = "Its status (default: the first `backlog` status of the node's workflow, else `todo`; `open` for a reflexion; none for a ressource)"
    )]
    pub status: Option<String>,

    #[arg(
        long,
        value_name = "REF",
        help = "Its parent: a story for a task, an epic for a story"
    )]
    pub parent: Option<String>,

    #[arg(
        long,
        value_name = "NAME",
        help = "The release it is delivered in, a release of the node's list"
    )]
    pub release: Option<String>,

    #[arg(long, help = "Its size in points: 1, 2, 3, 5, 8 or 13")]
    pub size: Option<u64>,

    #[arg(long, value_parser = ["low", "medium", "high"])]
    pub impact: Option<String>,

    #[arg(long, value_parser = ["low", "medium", "high"])]
    pub priority: Option<String>,

    #[arg(
        long = "type",
        value_name = "TYPE",
        help = "Its type, a value of the node's [fields.type] when declared"
    )]
    pub item_type: Option<String>,

    #[arg(
        long = "depends-on",
        value_name = "REF",
        help = "An item it waits for; repeat for several"
    )]
    pub depends_on: Vec<String>,

    #[arg(
        long = "refs",
        value_name = "REF",
        help = "A pointer to an ADR, a pull request or a document; repeat for several"
    )]
    pub refs: Vec<String>,

    #[arg(
        long = "set",
        value_name = "KEY=VALUE",
        help = "Any other key, as `ariane set` writes it (`key=value`, `key+=entry`); repeat for several"
    )]
    pub set: Vec<String>,

    #[arg(
        long,
        value_name = "TEXT",
        help = "Its Markdown body; `-` reads it from standard input"
    )]
    pub body: Option<String>,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane set`: the item and the changes to its header.
#[derive(Args)]
pub struct SetArgs {
    #[arg(help = "The item: `<node>#<id>`, or a bare id within the node of the current directory")]
    pub reference: String,

    #[arg(
        required = true,
        value_name = "KEY=VALUE",
        help = "`key=value` replaces, `key=` removes, `key+=entry` and `key-=entry` add to and remove from a list; applied in order"
    )]
    pub assignments: Vec<String>,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane body`: the item and one way to write its body.
#[derive(Args)]
#[command(group(clap::ArgGroup::new("mode").required(true).multiple(false)))]
pub struct BodyArgs {
    #[arg(help = "The item: `<node>#<id>`, or a bare id within the node of the current directory")]
    pub reference: String,

    #[arg(
        long,
        group = "mode",
        value_name = "TEXT",
        allow_hyphen_values = true,
        help = "Add the text as a block at the end of the body; `-` reads it from standard input"
    )]
    pub append: Option<String>,

    #[arg(
        long,
        group = "mode",
        num_args = 2,
        value_names = ["HEADING", "TEXT"],
        allow_hyphen_values = true,
        help = "Add the text at the end of the `## HEADING` section, created at the end of the body when missing; `-` reads the text from standard input"
    )]
    pub section: Option<Vec<String>>,

    #[arg(
        long,
        group = "mode",
        value_name = "TEXT",
        allow_hyphen_values = true,
        help = "Replace the body, its leading `# ` heading kept; `-` reads it from standard input"
    )]
    pub replace: Option<String>,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane ask`: the node, the title, whom it is asked to, its
/// options and recommendation, what it shows with and what it blocks.
#[derive(Args)]
pub struct AskArgs {
    #[arg(help = "The node whose work this question decides")]
    pub node: String,

    pub title: String,

    #[arg(
        long = "to",
        value_name = "HANDLE",
        required = true,
        help = "A person who must answer, a handle of [people]; repeat for several"
    )]
    pub to: Vec<String>,

    #[arg(
        long = "by",
        value_name = "HANDLE|agent",
        help = "Who needs the answer: a handle of [people], or `agent`"
    )]
    pub by: Option<String>,

    #[arg(
        long = "option",
        value_name = "ID=LABEL[:SUMMARY]",
        help = "One choice offered; repeat for several, in the order shown"
    )]
    pub option: Vec<String>,

    #[arg(
        long = "recommend",
        value_name = "ID",
        help = "The id of the recommended option"
    )]
    pub recommend: Option<String>,

    #[arg(
        long,
        help = "A story or an epic this question shows with (SPEC.md §1.3)"
    )]
    pub parent: Option<String>,

    #[arg(
        long = "blocks",
        value_name = "REF",
        help = "An item that cannot proceed before the answer: adds this question to its depends_on; repeat for several"
    )]
    pub blocks: Vec<String>,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane answer`: the question, the answer given one way,
/// its reasoning and outcome, and how to plan the tasks it leads to.
#[derive(Args)]
#[command(group(clap::ArgGroup::new("given").required(true).multiple(false)))]
pub struct AnswerArgs {
    #[arg(
        help = "The question: `<node>#<id>`, or a bare id within the node of the current directory"
    )]
    pub reference: String,

    #[arg(group = "given", help = "The id of the chosen option")]
    pub option: Option<String>,

    #[arg(
        long,
        group = "given",
        help = "The answer, free text, for a question without options"
    )]
    pub text: Option<String>,

    #[arg(
        long = "other",
        value_name = "ID=LABEL",
        group = "given",
        help = "Adds this option to the question, then chooses it"
    )]
    pub other: Option<String>,

    #[arg(long, group = "given", help = "No answer to give: drops the question")]
    pub drop: bool,

    #[arg(
        long,
        help = "The reasoning of the answer, for the ## Réponse section of the body"
    )]
    pub reason: Option<String>,

    #[arg(
        long = "outcome",
        value_name = "REF",
        conflicts_with = "drop",
        help = "An item the answer produced, besides the tasks planned here; repeat for several"
    )]
    pub outcome: Vec<String>,

    #[arg(
        long = "task",
        value_name = "TITLE",
        conflicts_with = "drop",
        help = "Plans a task from the answer without asking; repeat for several"
    )]
    pub task: Vec<String>,

    #[arg(
        long,
        conflicts_with_all = ["task", "drop"],
        help = "Skip the offer to plan tasks"
    )]
    pub no_tasks: bool,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane rank`: the item, and exactly one place for it.
#[derive(Args)]
#[command(group(clap::ArgGroup::new("place").required(true).multiple(false)))]
pub struct RankArgs {
    #[arg(help = "The item: `<node>#<id>`, or a bare id within the node of the current directory")]
    pub reference: String,

    #[arg(
        long,
        group = "place",
        help = "Place it right before this item, of the same node and kind"
    )]
    pub before: Option<String>,

    #[arg(
        long,
        group = "place",
        help = "Place it right after this item, of the same node and kind"
    )]
    pub after: Option<String>,

    #[arg(long, group = "place", help = "Place it first")]
    pub top: bool,

    #[arg(long, group = "place", help = "Place it after the last ranked item")]
    pub bottom: bool,

    #[arg(
        long,
        group = "place",
        help = "Remove its rank: it goes back among the unranked items"
    )]
    pub clear: bool,
}

/// Arguments of `ariane focus`: the item, and the agent session to attach to
/// it, which the hook passes.
#[derive(Args)]
pub struct FocusArgs {
    #[arg(help = "The item: `<node>#<id>`, or a bare id within the node of the current directory")]
    pub reference: String,

    #[arg(
        long,
        help = "The agent to attach, `<session>` or `<session>/<agent>` for a subagent (the Claude Code hook notes it on its own)"
    )]
    pub session: Option<String>,
}

/// Arguments of `ariane links`: an optional node scope, `apply` to write (a
/// dry run otherwise), and `json` to print the proposals as JSON.
#[derive(Args)]
pub struct LinksArgs {
    #[arg(
        long,
        help = "Only the items of this node and its descendants (default: the node of the current directory)"
    )]
    pub node: Option<String>,

    #[arg(
        long,
        conflicts_with = "node",
        help = "Cover the whole tree, wherever the command runs"
    )]
    pub all: bool,

    #[arg(long, help = "Only this item, `<node>#<id>`")]
    pub item: Option<String>,

    #[arg(
        long,
        help = "Record the pull requests found. Without it, print them and write nothing"
    )]
    pub apply: bool,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane people`: a subcommand, or none to list; a node scope
/// and `json` for the list.
#[derive(Args)]
pub struct PeopleArgs {
    #[command(subcommand)]
    pub command: Option<PeopleCommand>,

    #[arg(long, help = "Only the directories that concern this node")]
    pub node: Option<String>,

    #[arg(long)]
    pub json: bool,
}

/// The subcommands of `ariane people`. Each names the node that declares the
/// person (the one with the `[tracker]`).
#[derive(Subcommand)]
pub enum PeopleCommand {
    #[command(about = "Declare a person in a node's node.toml")]
    Add {
        node: String,
        handle: String,
        #[arg(long)]
        name: String,
        #[arg(long, help = "The person's monday user id")]
        monday: Option<i64>,
    },
    #[command(about = "Change a person's name or monday id; no item changes")]
    Set {
        node: String,
        handle: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        monday: Option<i64>,
        #[arg(long, conflicts_with = "monday", help = "Remove the monday id")]
        no_monday: bool,
    },
    #[command(
        about = "Rename a handle, in node.toml and in every item that waits for, asks, is asked or is held by the person"
    )]
    Rename {
        node: String,
        handle: String,
        to: String,
    },
    #[command(about = "Remove a person no item waits for and who holds no task any more")]
    Remove { node: String, handle: String },
    #[command(about = "Find monday users by name, to get their id")]
    Find {
        #[arg(long)]
        account: String,
        name: String,
    },
}

/// Arguments of `ariane release`: one subcommand, each writing at once.
#[derive(Args)]
pub struct ReleaseArgs {
    #[command(subcommand)]
    pub command: ReleaseCommand,
}

/// The subcommands of `ariane release`. Those that change the list name the
/// node that declares it.
#[derive(Subcommand)]
pub enum ReleaseCommand {
    #[command(about = "Declare a release in a node's node.toml, last unless placed")]
    Add(ReleaseAddArgs),
    #[command(about = "Move a release to another place of the delivery order")]
    Move(ReleaseMoveArgs),
    #[command(about = "Rename a release, in node.toml and in every item that names it")]
    Rename {
        node: String,
        name: String,
        to: String,
    },
    #[command(about = "Remove a release no item names any more")]
    Remove { node: String, name: String },
    #[command(
        about = "Mark a release as parking or not, and set or clear its target date and the releases it waits for"
    )]
    Set(ReleaseSetArgs),
    #[command(about = "Plan an epic, a story or a task in a release, or in none")]
    Assign(ReleaseAssignArgs),
    #[command(
        about = "Close a delivered release: archive its finished work, mark it closed, print its changelog entry"
    )]
    Close(ReleaseCloseArgs),
    #[command(about = "Print the changelog entry of a release")]
    Changelog(ReleaseChangelogArgs),
}

/// Arguments of `ariane release close`: the node, the release, whether to
/// carry its open work over, to only print the plan, to print JSON.
#[derive(Args)]
pub struct ReleaseCloseArgs {
    #[arg(help = "The node that declares the release list")]
    pub node: String,
    pub name: String,

    #[arg(
        long,
        help = "Move the open work to the next release instead of refusing"
    )]
    pub carry_over: bool,

    #[arg(long, help = "Print what would be done, and write nothing")]
    pub dry_run: bool,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane release changelog`: the node, the release, and
/// whether to print the structured entry as JSON.
#[derive(Args)]
pub struct ReleaseChangelogArgs {
    #[arg(help = "The node that declares the release list")]
    pub node: String,
    pub name: String,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane release add`: the node, the name, an optional place,
/// and the release's optional marks.
#[derive(Args)]
#[command(group(clap::ArgGroup::new("place").multiple(false)))]
pub struct ReleaseAddArgs {
    #[arg(help = "The node that declares the release list")]
    pub node: String,
    pub name: String,

    #[arg(long, group = "place", help = "Place it right before this release")]
    pub before: Option<String>,

    #[arg(long, group = "place", help = "Place it right after this release")]
    pub after: Option<String>,

    #[arg(long, group = "place", help = "Place it first")]
    pub top: bool,

    #[arg(
        long,
        help = "A release that is never scheduled nor closed, such as `plus-tard`"
    )]
    pub parking: bool,

    #[arg(long, help = "The desired date, YYYY-MM-DD")]
    pub target: Option<String>,

    #[arg(
        long = "depends-on",
        value_name = "NODE@RELEASE",
        help = "A release delivered before any of its work starts, `@<release>` for one of the same list; repeat for several"
    )]
    pub depends_on: Vec<String>,
}

/// Arguments of `ariane release move`: the node, the release, and exactly one
/// place for it.
#[derive(Args)]
#[command(group(clap::ArgGroup::new("place").required(true).multiple(false)))]
pub struct ReleaseMoveArgs {
    #[arg(help = "The node that declares the release list")]
    pub node: String,
    pub name: String,

    #[arg(long, group = "place", help = "Place it right before this release")]
    pub before: Option<String>,

    #[arg(long, group = "place", help = "Place it right after this release")]
    pub after: Option<String>,

    #[arg(long, group = "place", help = "Place it first")]
    pub top: bool,

    #[arg(long, group = "place", help = "Place it last")]
    pub bottom: bool,
}

/// Arguments of `ariane release set`: the node, the release, and at least one
/// mark to change.
#[derive(Args)]
#[command(group(clap::ArgGroup::new("marks").required(true).multiple(true)))]
pub struct ReleaseSetArgs {
    #[arg(help = "The node that declares the release list")]
    pub node: String,
    pub name: String,

    #[arg(
        long,
        group = "marks",
        conflicts_with = "no_parking",
        help = "Make it a parking release: never scheduled nor closed"
    )]
    pub parking: bool,

    #[arg(long, group = "marks", help = "Make it a scheduled release again")]
    pub no_parking: bool,

    #[arg(
        long,
        group = "marks",
        conflicts_with = "no_target",
        help = "The desired date, YYYY-MM-DD"
    )]
    pub target: Option<String>,

    #[arg(long, group = "marks", help = "Remove its target date")]
    pub no_target: bool,

    #[arg(
        long = "depends-on",
        value_name = "NODE@RELEASE",
        group = "marks",
        conflicts_with = "no_depends_on",
        help = "Replace the releases it waits for, `@<release>` for one of the same list; repeat for several"
    )]
    pub depends_on: Vec<String>,

    #[arg(long, group = "marks", help = "Remove the releases it waits for")]
    pub no_depends_on: bool,
}

impl ReleaseSetArgs {
    /// `Some(true)` for `--parking`, `Some(false)` for `--no-parking`.
    pub fn parking(&self) -> Option<bool> {
        match (self.parking, self.no_parking) {
            (true, _) => Some(true),
            (_, true) => Some(false),
            _ => None,
        }
    }

    /// `Some(Some(date))` for `--target`, `Some(None)` for `--no-target`.
    pub fn target(&self) -> Option<Option<&str>> {
        match (&self.target, self.no_target) {
            (Some(date), _) => Some(Some(date.as_str())),
            (None, true) => Some(None),
            (None, false) => None,
        }
    }

    /// The references of `--depends-on`, an empty list for `--no-depends-on`,
    /// `None` when neither is given.
    pub fn depends_on(&self) -> Option<&[String]> {
        (!self.depends_on.is_empty() || self.no_depends_on).then_some(self.depends_on.as_slice())
    }
}

/// Arguments of `ariane release assign`: the item, and a release or `none`.
#[derive(Args)]
#[command(group(clap::ArgGroup::new("release").required(true).multiple(false)))]
pub struct ReleaseAssignArgs {
    #[arg(help = "The item: `<node>#<id>`, or a bare id within the node of the current directory")]
    pub reference: String,

    #[arg(group = "release", help = "A release of the item's node")]
    pub name: Option<String>,

    #[arg(
        long,
        group = "release",
        help = "Remove its release: it takes its story's or its epic's"
    )]
    pub none: bool,
}

/// Arguments of `ariane estimates`: the node to describe, or a subcommand
/// that changes its own `[estimates]`, and `json` to print JSON.
#[derive(Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct EstimatesArgs {
    #[command(subcommand)]
    pub command: Option<EstimatesCommand>,

    #[arg(help = "The node to describe (default: the node of the current directory)")]
    pub node: Option<String>,

    #[arg(long)]
    pub json: bool,
}

/// The subcommands of `ariane estimates`, each writing the node's own
/// `node.toml`; the other keys keep being inherited.
#[derive(Subcommand)]
pub enum EstimatesCommand {
    #[command(
        about = "Set a key of the node's [estimates]: 1, 2, 3, 5, 8, 13 (hours of that size), default (a size), test_ratio, tester (owner, others)"
    )]
    Set {
        node: String,
        key: String,
        #[arg(allow_negative_numbers = true)]
        value: String,
    },
    #[command(about = "Remove a key of the node's [estimates]: it is inherited again")]
    Unset { node: String, key: String },
}

/// Arguments of `ariane node`: the node to describe, or a subcommand that
/// changes its own settings, and `json` to print JSON.
#[derive(Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct NodeArgs {
    #[command(subcommand)]
    pub command: Option<NodeCommand>,

    #[arg(help = "The node to describe (default: the node of the current directory)")]
    pub node: Option<String>,

    #[arg(long)]
    pub json: bool,
}

/// The subcommands of `ariane node`, each writing the node's own `node.toml`.
#[derive(Subcommand)]
pub enum NodeCommand {
    #[command(
        about = "Set the node's description, or a feature: epics, stories, stories.roles, stories.personas, questions, reflexions, ressources"
    )]
    Set {
        node: String,
        #[arg(
            long,
            conflicts_with = "no_description",
            help = "The node's description in Markdown; `-` reads it from standard input"
        )]
        description: Option<String>,
        #[arg(long, help = "Remove the node's description")]
        no_description: bool,
        #[arg(
            long = "feature",
            value_name = "FEATURE=on|off|inherit",
            help = "Switch a feature on or off, or inherit it again; repeat for several"
        )]
        features: Vec<String>,
        #[arg(long)]
        json: bool,
    },
}

/// The trackers Ariane has a connector for (ADR-0011).
#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Connector {
    Monday,
}

/// Arguments of `ariane connect`: the tracker and the account whose token to store.
#[derive(Args)]
pub struct ConnectArgs {
    #[arg(value_enum)]
    pub connector: Connector,

    #[arg(
        long,
        help = "The account, as the node's [tracker] names it (`account = …`)"
    )]
    pub account: String,
}

/// Arguments of `ariane sync`: the tracker, a node scope or one item, `apply`
/// to send (a dry run otherwise), and `json` to print the plan as JSON.
#[derive(Args)]
pub struct SyncArgs {
    #[arg(value_enum)]
    pub connector: Connector,

    #[arg(
        long,
        help = "Only the items of this node and its descendants (default: the node of the current directory)"
    )]
    pub node: Option<String>,

    #[arg(
        long,
        conflicts_with = "node",
        help = "Cover the whole tree, wherever the command runs"
    )]
    pub all: bool,

    #[arg(long, help = "Only this item, `<node>#<id>`")]
    pub item: Option<String>,

    #[arg(
        long,
        help = "Update the tracker. Without it, print what would change and send nothing"
    )]
    pub apply: bool,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane claim`: the task, and `json` to print the outcome as
/// JSON.
#[derive(Args)]
pub struct ClaimArgs {
    #[arg(help = "The task: `<node>#<id>`, or a bare id within the node of the current directory")]
    pub reference: String,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane next`: an optional node scope, `claim` to claim the
/// task found, and `json` to print it as JSON.
#[derive(Args)]
pub struct NextArgs {
    #[arg(help = "The node to look in, with its descendants; the current directory's by default")]
    pub node: Option<String>,

    #[arg(long, conflicts_with = "node", help = "Look in the whole tree")]
    pub all: bool,

    #[arg(long, help = "Claim the task found, as `ariane claim` does")]
    pub claim: bool,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane status`: the item and the status it takes, whom it
/// waits for, the answers to the question of a drop, or a subcommand that
/// changes the workflow itself.
#[derive(Args)]
#[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
pub struct StatusArgs {
    #[command(subcommand)]
    pub command: Option<StatusCommand>,

    #[arg(
        required = true,
        help = "The item: `<node>#<id>`, or a bare id within the node of the current directory"
    )]
    pub reference: Option<String>,

    #[arg(
        required = true,
        help = "The status it takes, a status id of its node's workflow"
    )]
    pub status: Option<String>,

    #[arg(
        long = "for",
        value_name = "HANDLE",
        help = "Whom the item waits for, a handle of the node's [people]; repeat for several. Required to enter a status of the `waiting` category"
    )]
    pub waiting_for: Vec<String>,

    #[arg(
        long = "on",
        value_name = "REASON",
        value_parser = ["review", "validation", "answer", "other"],
        help = "Why the item waits"
    )]
    pub waiting_on: Option<String>,

    #[command(flatten)]
    pub dependents: DependentsArgs,

    #[arg(long, help = "Do not send the new status to the item's tracker ticket")]
    pub no_sync: bool,

    #[arg(long)]
    pub json: bool,
}

/// The answers to the question a drop asks of the dependents of the dropped
/// work (SPEC.md §1.3 *Dropping*): one for all, or one per dependent.
#[derive(Args, Clone, Default)]
pub struct DependentsArgs {
    #[arg(
        long = "dependents",
        value_enum,
        value_name = "ANSWER",
        help = "What becomes of every dependent of dropped work: `remove` the dependency, `drop` the dependent too, `keep` the dependency"
    )]
    pub all: Option<crate::status::change::Answer>,

    #[arg(
        long = "dependent",
        value_name = "REF=ANSWER",
        help = "What becomes of one dependent, `<node>#<id>=remove|drop|keep`; repeat for several; wins over `--dependents`"
    )]
    pub each: Vec<String>,
}

/// The subcommands of `ariane status` that change a node's workflow (SPEC.md
/// §1.5 *Changing a workflow*). Each names the node whose `node.toml`
/// declares it.
#[derive(Subcommand)]
pub enum StatusCommand {
    #[command(
        about = "Rename a status id of a node's workflow, in its node.toml and in every item using it, archives included"
    )]
    Rename {
        node: String,
        old: String,
        new: String,
        #[arg(long)]
        json: bool,
    },
    #[command(
        about = "Remove a status of a node's workflow, moving every item using it, archives included, into another status"
    )]
    Remove {
        node: String,
        status: String,
        #[arg(
            long,
            value_name = "STATUS",
            help = "The status the items using it move to"
        )]
        into: Option<String>,
        #[command(flatten)]
        dependents: DependentsArgs,
        #[arg(long)]
        json: bool,
    },
}

/// Arguments of `ariane unclaim`: the task, `force` to release someone
/// else's claim, and `json` to print the outcome as JSON.
#[derive(Args)]
pub struct UnclaimArgs {
    #[arg(help = "The task: `<node>#<id>`, or a bare id within the node of the current directory")]
    pub reference: String,

    #[arg(long, help = "Release the claim whoever holds it, naming the holder")]
    pub force: bool,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane whoami`: `json` to print the claimant as JSON.
#[derive(Args)]
pub struct WhoamiArgs {
    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane hook`: the agent harness that runs it.
#[derive(Args)]
pub struct HookArgs {
    #[command(subcommand)]
    pub harness: HookHarness,
}

/// The harnesses `ariane hook` knows.
#[derive(Subcommand)]
pub enum HookHarness {
    #[command(
        about = "Claude Code hook on Bash: before (`PreToolUse`), names the agent to `claim`, `next`, `unclaim`, `whoami`; after (`PostToolUse`), notes `ariane focus`, records branches and pull requests"
    )]
    ClaudeCode,
}

/// Arguments of `ariane doctor`: an optional node scope, `strict` to fail on
/// warnings, and `json` to print the findings as JSON.
#[derive(Args)]
pub struct DoctorArgs {
    #[arg(
        long,
        help = "Only check this node and its descendants (default: the node of the current directory)"
    )]
    pub node: Option<String>,

    #[arg(
        long,
        conflicts_with = "node",
        help = "Cover the whole tree, wherever the command runs"
    )]
    pub all: bool,

    #[arg(long, help = "Treat warnings as errors")]
    pub strict: bool,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane migrate`: an optional node scope, `apply` to write the
/// files (a dry run otherwise), and `json` to print the plan as JSON.
#[derive(Args)]
pub struct MigrateArgs {
    #[arg(
        long,
        help = "Only migrate this node and its descendants (default: the node of the current directory)"
    )]
    pub node: Option<String>,

    #[arg(
        long,
        conflicts_with = "node",
        help = "Cover the whole tree, wherever the command runs"
    )]
    pub all: bool,

    #[arg(
        long,
        help = "Write the migrated files. Without it, print the changes and write nothing"
    )]
    pub apply: bool,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane fix`: an optional node scope, `apply` to write the
/// repairs (a dry run otherwise), and `json` to print the plan as JSON.
#[derive(Args)]
pub struct FixArgs {
    #[arg(
        long,
        help = "Only repair the items of this node and its descendants (default: the node of the current directory)"
    )]
    pub node: Option<String>,

    #[arg(
        long,
        conflicts_with = "node",
        help = "Cover the whole tree, wherever the command runs"
    )]
    pub all: bool,

    #[arg(
        long,
        help = "Write the repairs. Without it, print the plan and write nothing"
    )]
    pub apply: bool,

    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane schema`: `json` to print the schema as JSON.
#[derive(Args)]
pub struct SchemaArgs {
    #[arg(long)]
    pub json: bool,
}

/// Arguments of `ariane serve`: the port to listen on, on the loopback interface
/// only (ADR-0012), and whether to open the browser once listening.
#[derive(Args)]
pub struct ServeArgs {
    #[arg(
        long,
        help = "Port to listen on, on 127.0.0.1 (default: `server.port` of the configuration, 27317)"
    )]
    pub port: Option<u16>,

    #[arg(
        long,
        help = "Open the interface in the browser once listening: by its name, http://<server.host>, when `ariane proxy setup` made it reach the front door, else on 127.0.0.1"
    )]
    pub open: bool,
}

/// Arguments of `ariane demo` (ADR-0032).
#[derive(Debug, Args)]
pub struct DemoArgs {
    #[arg(
        long,
        default_value_t = 27318,
        help = "Port to listen on, on 127.0.0.1, beside the port of `ariane serve`"
    )]
    pub port: u16,

    #[arg(long, help = "Open the interface in the browser once listening")]
    pub open: bool,
}

/// Arguments of `ariane proxy`: a subcommand, or the nodes whose routes the
/// front door serves alone, all of them when none is named.
#[derive(Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct ProxyArgs {
    #[command(subcommand)]
    pub command: Option<ProxyCommand>,

    #[arg(
        help = "Only the routes of these nodes, by path or last segment (default: every route); the interface's needs `ariane serve`"
    )]
    pub nodes: Vec<String>,
}

/// The subcommands of `ariane proxy`.
#[derive(Subcommand)]
pub enum ProxyCommand {
    #[command(
        about = "With sudo, until the next reboot: alias 127.0.0.2, redirect its port 80 to the front door, name the routes in /etc/hosts"
    )]
    Setup,
    #[command(
        about = "Check each link: the alias, the redirect, the front door, the names, each route's server"
    )]
    Status,
    #[command(about = "With sudo: undo what setup did")]
    Teardown,
}

/// Arguments of `ariane config`: the subcommand to run.
#[derive(Args)]
pub struct ConfigArgs {
    #[command(subcommand)]
    pub command: ConfigCommand,
}

/// The subcommands of `ariane config`. `Init` takes `force` to overwrite an
/// existing file, and sets `repo` from the global `--repo`: an option of its
/// own under the same name would clash with it; `Get` and `Set` take a dotted
/// key such as `server.port`.
#[derive(Subcommand)]
pub enum ConfigCommand {
    #[command(about = "Print the path of the configuration file")]
    Path,
    #[command(
        about = "Create the configuration file with its defaults, and `repo` set from --repo or ARIANE_REPO"
    )]
    Init {
        #[arg(long, help = "Overwrite an existing file")]
        force: bool,
    },
    #[command(about = "Print the value of a key, such as server.port")]
    Get {
        #[arg(help = "Dotted key, such as server.port")]
        key: String,
    },
    #[command(about = "Set a key, keeping the file's comments and layout")]
    Set {
        #[arg(help = "Dotted key, such as server.port")]
        key: String,
        #[arg(help = "New value; a list is written as `a, b` or `[\"a\", \"b\"]`")]
        value: String,
    },
    #[command(about = "Open the configuration in $VISUAL or $EDITOR, then validate it")]
    Edit,
    #[command(about = "Print the commented example generated from the schema")]
    Example,
}

/// Arguments of `ariane settings`: an optional subcommand, and `json` to print
/// the settings as JSON.
#[derive(Args)]
pub struct SettingsArgs {
    #[command(subcommand)]
    pub command: Option<SettingsCommand>,

    #[arg(long)]
    pub json: bool,
}

/// The subcommands of `ariane settings`. `Set` takes a dotted key such as
/// `theme.primary`.
#[derive(Subcommand)]
pub enum SettingsCommand {
    #[command(
        about = "Set a key: theme.primary, theme.secondary (#rrggbb) or dashboard.pinned (a, b)"
    )]
    Set {
        #[arg(help = "Dotted key, such as theme.primary")]
        key: String,
        #[arg(help = "New value: a color `#rrggbb`, or nodes written `a, b`")]
        value: String,
    },
}

/// Arguments of `ariane calendar`: the node to describe, or the `edit`
/// subcommand, and `json` to print JSON.
#[derive(Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct CalendarArgs {
    #[command(subcommand)]
    pub command: Option<CalendarCommand>,

    #[arg(
        help = "The node to describe (default: the node of the current directory, else every node with blocks)"
    )]
    pub node: Option<String>,

    #[arg(long)]
    pub json: bool,
}

/// The subcommands of `ariane calendar`.
#[derive(Subcommand)]
pub enum CalendarCommand {
    #[command(
        about = "Open calendar.toml in $VISUAL or $EDITOR, and save it only once it is valid"
    )]
    Edit,
    #[command(
        about = "Set a node's blocks, focus and days off, or without a node the time zone, the days off and the busy slots of every node"
    )]
    Set(CalendarSetArgs),
    #[command(about = "Remove a node's table from calendar.toml")]
    Unset {
        #[arg(help = "The node whose table goes")]
        node: String,
    },
}

/// Arguments of `ariane calendar set`: a node and what changes in its table,
/// or no node and the global keys; at least one change.
#[derive(Args)]
#[command(group(clap::ArgGroup::new("changes").required(true).multiple(true)))]
pub struct CalendarSetArgs {
    #[arg(help = "The node whose table changes; without it, the keys of every node")]
    pub node: Option<String>,

    #[arg(
        long,
        group = "changes",
        requires = "node",
        help = "The node's blocks, replacing its old ones: `mon-fri 09:00-18:00; sat 10:00-13:00`, empty for none"
    )]
    pub blocks: Option<String>,

    #[arg(
        long,
        group = "changes",
        requires = "node",
        conflicts_with = "no_focus",
        help = "The share of the blocks that is focused work, above 0 and at most 1"
    )]
    pub focus: Option<f64>,

    #[arg(
        long,
        group = "changes",
        requires = "node",
        help = "Remove the node's focus: it counts as 1"
    )]
    pub no_focus: bool,

    #[arg(
        long,
        group = "changes",
        help = "Days off, replacing the old ones: `2026-12-24..2027-01-02, 2027-05-01`, empty for none; the node's, else every node's"
    )]
    pub days_off: Option<String>,

    #[arg(
        long,
        group = "changes",
        conflicts_with = "node",
        help = "The IANA time zone of every block, such as Europe/Paris"
    )]
    pub timezone: Option<String>,

    #[arg(
        long,
        group = "changes",
        conflicts_with = "node",
        help = "The busy slots of every node, replacing the old ones: `tue,thu 19:00-22:00 Lyre; fri 19:00-22:00 every 2 since 2026-12-11 Choir`, empty for none"
    )]
    pub busy: Option<String>,
}

impl CalendarSetArgs {
    /// `Some(Some(focus))` for `--focus`, `Some(None)` for `--no-focus`.
    pub fn focus(&self) -> Option<Option<f64>> {
        match (self.focus, self.no_focus) {
            (Some(focus), _) => Some(Some(focus)),
            (None, true) => Some(None),
            (None, false) => None,
        }
    }
}

/// Arguments of `ariane roadmap`: the node to forecast, the release to read
/// alone, and `json` to print the forecast as JSON.
#[derive(Args)]
pub struct RoadmapArgs {
    #[arg(help = "The node to forecast (default: the node of the current directory)")]
    pub node: Option<String>,

    #[arg(
        long,
        conflicts_with = "json",
        help = "Print this release only; the JSON always holds every release"
    )]
    pub release: Option<String>,

    #[arg(
        long,
        help = "Print the forecast as JSON, as `GET /api/roadmap?node=<node>` serves it"
    )]
    pub json: bool,
}

/// Arguments of `ariane service`: the subcommand to run.
#[derive(Args)]
pub struct ServiceArgs {
    #[command(subcommand)]
    pub command: ServiceCommand,
}

/// The subcommands of `ariane service`. `Logs` takes `follow` to keep
/// printing new lines.
#[derive(Subcommand)]
pub enum ServiceCommand {
    #[command(about = "Install and start the service; it restarts at login and after a crash")]
    Install,
    #[command(about = "Stop the service and remove it")]
    Uninstall,
    #[command(about = "Tell whether the service is installed and running")]
    Status,
    #[command(about = "Print the last lines of the server's log")]
    Logs {
        #[arg(long, short, help = "Keep printing new lines")]
        follow: bool,
    },
}
