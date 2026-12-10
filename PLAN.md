# PLAN.md: Threads (`th`) implementation plan

> Source of truth: `/Users/connor/Projects/Threads/THREADS.md`. This plan implements that spec exactly. Section references such as §3.4 point into it. Wherever the spec is silent, §11 of this plan states the resolution, and the implementation follows that resolution.

---

## 0. Architecture in one paragraph

`th` is a short pipeline: **parse → resolve context → run command → repr → print**.

- Clap parses argv into `cli::Command`.
- `Context` captures the process environment once: cwd, `$THREADS_DIR`, and the actor.
- A command turns its raw args into domain values, then runs inside one store transaction. Inside the transaction it works on an in-memory **`Snapshot`** of every issue. The command mutates the snapshot through domain methods, and the store saves only the issues that changed.
- The command returns an `Output` value. `repr` turns that value into text or JSON, and `main` prints it or prints `error: …` and picks the exit code.

Persistence needs just two operations: **load everything** and **save one issue aggregate**. Readiness, filtering, sorting, search, and cycle detection are pure Rust over the snapshot, so all of it can be unit-tested without SQLite.

---

## 1. Crate layout

```
Cargo.toml
clippy.toml
rustfmt.toml
src/
  main.rs                  Entry point: parse CLI, build Context, dispatch, repr, print, map errors to exit codes.
  cli.rs                   Clap derive definitions (Cli, Command, *Args). Holds no logic.
  context.rs               Process boundary: cwd, THREADS_DIR, actor resolution, stdin reading.
  error.rs                 The single crate-wide `Error` enum and `Result` alias.
  output.rs                The `Output` enum: what a command produced, independent of format.
  model/
    mod.rs                 Re-exports, plus the `serde_via_str!` macro shared by the text-backed value types.
    id.rs                  `IssueId`: strict parse, lenient user-input parse, random generation.
    fields.rs              Closed vocabularies: `Status`, `IssueType`, `Priority`.
    text.rs                Validated open text: `Title`, `Label`.
    timestamp.rs           `Timestamp`: UTC, microsecond precision, fixed RFC 3339 format.
    issue.rs               `Issue`, `Comment`, `NewIssue`; aggregate invariants.
    lifecycle.rs           State transitions on `Issue`: close, reopen, claim, set_status.
    patch.rs               `IssuePatch` and `Issue::apply`.
    snapshot.rs            `Snapshot`: every issue in memory; lookup, modify, blocked/ready, details.
    filter.rs              `IssueFilter`, plus `Snapshot::select` (filter, sort, limit).
    graph.rs               Shortest-path search; dependency and parent cycle checks on `Snapshot`.
  store/
    mod.rs                 `Store`: init/open, `read()` (deferred tx), `write()` (BEGIN IMMEDIATE unit of work).
    discover.rs            Store directory resolution (§2.2) and the init target (§5.1).
    schema.rs              Connection pragmas, user_version check, forward migrations.
    load.rs                SELECTs that assemble a `Snapshot` (4 queries).
    save.rs                UPSERT of one issue aggregate (row + labels + deps + comments).
    migrations/
      0001_initial.sql     The §7 DDL, verbatim minus the PRAGMA line.
  commands/
    mod.rs                 `dispatch(Command, &Context) -> Result<Output>`.
    input.rs               Shared arg→domain helpers (ids, labels, stdin-or-value text).
    init.rs  create.rs  show.rs  list.rs  ready.rs  search.rs  update.rs
    close.rs reopen.rs  dep.rs   comment.rs  where.rs  export.rs  import.rs  agents.rs
    agents.md              The §8 snippet, loaded with include_str!.
  repr/
    mod.rs                 `Format` and `repr(&Output, Format) -> Result<String>`.
    text.rs                Issue line (§6.1) and detail block (§6.3).
    json.rs                JSON documents (§6.2) and JSONL export.
tests/
  cli/
    main.rs                Single integration-test binary; declares the modules below.
    sandbox.rs             Temp-store harness that runs the real binary.
    init.rs create.rs show.rs list.rs ready.rs search.rs update.rs
    close_reopen.rs dep.rs comment.rs where_agents.rs export_import.rs concurrency.rs errors.rs
```

**About `where.rs`:** `where` is a keyword. Declare the module as `mod r#where;`, which loads `where.rs`, and call it as `r#where::run`. If that reads badly in review, the only allowed fallback is `#[path = "where.rs"] mod where_cmd;`. The file name stays the same as the command name either way.

### 1.1 Layering and dependency direction

```
            main
     ┌───────┼──────────┬─────────┐
    cli   commands    repr   context
     │   ┌──┼───┬──┐     │
     │ store │ output │ output
     │   │   │      │   │
     └──► model ◄───┴───┘
            │
          error   (leaf; used by everyone)
```

| Module     | May import                                       | Must never import |
|------------|--------------------------------------------------|-------------------|
| `error`    | std, external crates only                        | anything in crate |
| `model`    | `error`                                          | store, commands, repr, cli, context, output |
| `store`    | `model`, `error`                                 | commands, repr, cli, context, output |
| `output`   | `model`                                          | store, repr, commands |
| `repr`   | `output`, `model`, `error`                       | store, commands, cli, context |
| `cli`      | `model` (value types used as clap value parsers) | store, commands, repr |
| `context`  | `error`                                          | everything else |
| `commands` | `cli`, `context`, `store`, `model`, `output`, `error` | `repr` |
| `main`     | `cli`, `context`, `commands`, `repr`, `error`  | `store`, `model` directly |

Why this shape:

- **`model` is pure.** It does no I/O and knows nothing of SQL, clap, or terminals. Every rule in the spec (§3) lives here, so it is testable with plain values.
- **`store` only translates snapshots to rows and back.** Its public surface is four functions: `init`, `open`, `read`, `write`.
- **`commands` is the only layer that orchestrates.** It turns CLI strings into domain values, chooses a transaction, calls model methods, and returns `Output`. It never formats strings for the user, except the short spec-mandated confirmation messages (`Updated th-…`), which are data in `Output::Changed`.
- **`repr` is the only module that knows output formats.** No command branches on `--json`.

---

## 2. Dependencies

```toml
[package]
name = "threads"
version = "0.1.0"
edition = "2024"
rust-version = "1.85"

[[bin]]
name = "th"
path = "src/main.rs"

[dependencies]
clap       = { version = "4.5", default-features = false, features = ["std", "derive", "help", "usage", "error-context", "suggestions"] }
rusqlite   = { version = "0.37", features = ["bundled"] }   # use latest 0.x at implementation time
serde      = { version = "1", features = ["derive"] }
serde_json = "1"
chrono     = { version = "0.4", default-features = false, features = ["clock", "std"] }
getrandom  = "0.3"
thiserror  = "2"

[dev-dependencies]
tempfile = "3"

# Strict lint profile: the authoritative list lives in Cargo.toml.
# rustc: unsafe_code forbidden; rust_2018_idioms, missing_debug_implementations,
#        unused_qualifications, trivial casts, etc. denied.
# clippy: all + pedantic + nursery + cargo denied, plus curated restriction lints
#         (no unwrap/expect/panic/unreachable/todo, no print outside main, no `as`,
#         no indexing or string slicing, #[expect] with a reason instead of #[allow]).
# Group lints allowed: module_name_repetitions, missing_errors_doc,
#                      must_use_candidate, multiple_crate_versions.
```

| Crate | Why | Rejected alternative |
|---|---|---|
| `clap` (derive, no `color`) | Spec mandates clap-style usage errors with exit 2 and `--help`/`--version`. Dropping the `color` feature keeps output plain (§10). | hand-rolled parsing |
| `rusqlite` `bundled` | SQLite is the store. Bundling avoids depending on the system libsqlite version. | sqlx (async, heavy) |
| `serde` + `serde_json` | Issue JSON object, JSONL import/export, field order kept by struct order. | manual JSON |
| `chrono` (clock, std) | `Utc::now()`, `trunc_subsecs(6)`, `%.6f` formatting, `parse_from_rfc3339`. Less ceremony than `time`'s format descriptions. | `time` (needs 3 features plus format macros) |
| `getrandom` 0.3 | One call, `getrandom::fill(&mut [u8])`, gives OS CSPRNG bytes (§3.4). | `rand` (bigger, more API) |
| `thiserror` 2 | Removes about 60 lines of `Display`/`From` boilerplate for the one error enum. | `anyhow` (we want a typed enum, and only one) |
| `tempfile` (dev) | Temp store directories for integration tests. | none |

There is **no `assert_cmd` and no `predicates`**. Cargo exposes `env!("CARGO_BIN_EXE_th")` to integration tests, so `std::process::Command` plus plain `assert_eq!` on captured output does the job.

`clippy.toml`:
```toml
too-many-lines-threshold = 40
allow-unwrap-in-tests = true
allow-expect-in-tests = true
allow-panic-in-tests = true
allow-indexing-slicing-in-tests = true
allow-print-in-tests = true
allow-dbg-in-tests = true
```

`rustfmt.toml`:
```toml
edition = "2024"
max_width = 100
use_field_init_shorthand = true
```

CI and pre-commit gate: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`.

---

## 3. Core types

### 3.1 Principle: where validation lives

| Kind of input | Examples | Parsed by | Failure exit |
|---|---|---|---|
| **Closed vocabulary** | status, type, priority | clap, via `FromStr` on the model type | **2** (usage) |
| **Open text and references** | title, labels, IDs, description, comment body | command layer, via model constructors | **1** (runtime) |
| **Cross-field and cross-issue rules** | cycles, existence, closed/claimed state, closed_at⇔closed | model (`Snapshot`, `Issue` methods) | **1** |

Once a value has a domain type it is valid. No function re-checks a `Title` or `IssueId`.

### 3.2 Value types

```rust
// model/id.rs
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IssueId(String);                         // always "th-" + 5 × [0-9a-z]

impl IssueId {
    pub const PREFIX: &'static str = "th-";
    /// User input (§3.4): lowercase, optional prefix. Malformed → Error::NotFound.
    pub fn from_input(input: &str) -> Result<Self>;
    /// OS-random ID; caller handles collisions.
    pub fn random() -> Result<Self>;
    pub fn as_str(&self) -> &str;
}
impl FromStr for IssueId { type Err = Error; /* strict: exact canonical form */ }
impl fmt::Display for IssueId { /* f.pad(&self.0) */ }
```

`random()` uses rejection sampling: fill a 16-byte buffer, keep bytes `< 252` (252 = 7·36), map each with `b % 36` into `b"0123456789abcdefghijklmnopqrstuvwxyz"`, and refill until 5 characters are collected.

```rust
// model/fields.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status { Open, InProgress, Closed }
impl Status {
    pub const NOT_CLOSED: [Status; 2] = [Status::Open, Status::InProgress];
    pub fn as_str(self) -> &'static str;            // "open" | "in_progress" | "closed"
}
// FromStr error: Error::Invalid(format!("unknown status \"{s}\""))

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IssueType { Task, Bug, Feature, Epic, Chore }   // same API; "unknown type \"{s}\""

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Priority(u8);                              // 0..=4
impl Priority { pub const DEFAULT: Priority = Priority(2); }
impl TryFrom<u8> for Priority { type Error = Error; }
impl From<Priority> for u8 {}
impl FromStr for Priority { /* "2" | "P2" | "p2" */ }
impl fmt::Display for Priority { /* "2"; the repr layer adds the "P" */ }
```

Every `Display` for these types uses **`f.pad(self.as_str())`**. That makes `{status:<11}` and `{type:<7}` pad correctly in §6.1. Plain `write!` would silently ignore the width.

```rust
// model/text.rs
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Title(String);   // stored trimmed; 1..=500 chars (chars().count())
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Label(String);   // non-empty, no whitespace, no ','
// both: FromStr<Err = Error> + Display + as_str()

// model/timestamp.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(DateTime<Utc>);
impl Timestamp {
    pub fn now() -> Self;                              // Utc::now().trunc_subsecs(6)
    pub fn format_seconds(self) -> String;             // "%Y-%m-%dT%H:%M:%SZ" (for show)
}
impl Display for Timestamp { /* "%Y-%m-%dT%H:%M:%S%.6fZ" */ }
impl FromStr for Timestamp { /* parse_from_rfc3339 → Utc → trunc_subsecs(6) */ }
```

Text-backed types get serde through a single macro in `model/mod.rs`. This is the one way they serialize:

```rust
macro_rules! serde_via_str {
    ($($ty:ty),+ $(,)?) => {$(
        impl serde::Serialize for $ty {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }
        impl<'de> serde::Deserialize<'de> for $ty {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
            }
        }
    )+};
}
serde_via_str!(IssueId, Status, IssueType, Title, Label, Timestamp);
```

As a result, an import line with `"status":"blocked"` fails with the domain message `unknown status "blocked"`, which is exactly the spec's example.

### 3.3 Aggregate

```rust
// model/issue.rs — field order IS the JSON key order (§6.2)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Issue {
    pub id: IssueId,
    pub title: Title,
    pub description: String,
    pub status: Status,
    #[serde(rename = "type")]
    pub issue_type: IssueType,
    pub priority: Priority,
    #[serde(deserialize_with = "nullable")]
    pub assignee: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub parent: Option<IssueId>,
    pub labels: BTreeSet<Label>,          // BTreeSet ⇒ sorted output for free
    pub blocked_by: BTreeSet<IssueId>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[serde(deserialize_with = "nullable")]
    pub closed_at: Option<Timestamp>,
    #[serde(deserialize_with = "nullable")]
    pub close_reason: Option<String>,
    pub comments: Vec<Comment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comment { pub author: String, pub body: String, pub created_at: Timestamp }

/// With `deserialize_with`, serde no longer treats a missing Option field as None,
/// so a missing key is an error ("complete" Issue object, §5.15) while `null` stays allowed.
fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}

pub struct NewIssue {
    pub title: Title,
    pub description: String,
    pub issue_type: IssueType,
    pub priority: Priority,
    pub assignee: Option<String>,
    pub parent: Option<IssueId>,
    pub labels: BTreeSet<Label>,
    pub blocked_by: BTreeSet<IssueId>,
}

impl NewIssue {
    pub fn into_issue(self, id: IssueId, now: Timestamp) -> Issue;
}
impl Comment {
    pub fn new(author: String, body: String, now: Timestamp) -> Result<Self>; // rejects blank body
}
impl Issue {
    /// Aggregate rules that serde cannot express: closed_at ⇔ closed,
    /// close_reason ⇒ closed, comment bodies non-blank, assignee non-empty.
    pub fn check_invariants(&self) -> Result<()>;
    /// Case-insensitive substring over title, description, comment bodies (§5.6).
    pub fn mentions(&self, needle_lowercase: &str) -> bool;
    pub fn sort_key(&self) -> (Priority, Timestamp, &IssueId);  // §3.6
}
```

```rust
// model/lifecycle.rs
impl Issue {
    pub fn close(&mut self, reason: Option<String>, now: Timestamp) -> Result<()>; // AlreadyClosed
    pub fn reopen(&mut self) -> Result<()>;                                         // NotClosed
    pub fn claim(&mut self, actor: &str) -> Result<()>;                             // Closed | Claimed
    pub fn set_status(&mut self, status: Status) -> Result<()>; // rejects Closed target and any change on a closed issue
}

// model/patch.rs
#[derive(Debug, Default)]
pub struct IssuePatch {
    pub title: Option<Title>,
    pub description: Option<String>,
    pub status: Option<Status>,
    pub issue_type: Option<IssueType>,
    pub priority: Option<Priority>,
    pub assignee: Option<Option<String>>,   // outer: change it?  inner: None clears
    pub parent: Option<Option<IssueId>>,
    pub add_labels: Vec<Label>,
    pub remove_labels: Vec<Label>,
}
impl Issue { pub fn apply(&mut self, patch: &IssuePatch) -> Result<()>; }
```

Claim needs no special code for its no-op case. If the actor already holds the claim, `claim` writes the same values back, the issue compares equal to the original, and nothing is saved or touched (see §11, items 4 and 6, of this plan).

### 3.4 Snapshot, filters, graph

```rust
// model/snapshot.rs
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot { issues: BTreeMap<IssueId, Issue> }   // BTreeMap ⇒ id-sorted iteration (export)

impl Snapshot {
    pub fn from_issues(issues: impl IntoIterator<Item = Issue>) -> Self;
    pub fn issues(&self) -> impl Iterator<Item = &Issue>;
    pub fn get(&self, id: &IssueId) -> Option<&Issue>;
    pub fn require(&self, id: &IssueId) -> Result<&Issue>;          // Error::NotFound
    pub fn contains(&self, id: &IssueId) -> bool;
    pub fn insert(&mut self, issue: Issue) -> Option<Issue>;        // replace; returns previous
    /// Applies `change` to a copy; if the copy differs, sets updated_at = now and stores it.
    pub fn modify(&mut self, id: &IssueId, now: Timestamp,
                  change: impl FnOnce(&mut Issue) -> Result<()>) -> Result<&Issue>;
    pub fn unique_id(&self, random: impl FnMut() -> Result<IssueId>) -> Result<IssueId>; // ≤10 tries
    pub fn changed_since<'a>(&'a self, before: &'a Snapshot) -> impl Iterator<Item = &'a Issue>;
    pub fn is_blocked(&self, issue: &Issue) -> bool;                // §3.5
    pub fn is_ready(&self, issue: &Issue) -> bool;
    pub fn detail(&self, id: &IssueId) -> Result<IssueDetail>;
}

#[derive(Debug, Clone)]
pub struct IssueRef { pub id: IssueId, pub status: Status, pub title: Title }
#[derive(Debug, Clone)]
pub struct IssueDetail {
    pub issue: Issue,
    pub blocked_by: Vec<IssueRef>,   // id ascending
    pub blocks: Vec<IssueRef>,       // reverse deps, id ascending
    pub children: Vec<IssueRef>,     // id ascending
}

// model/filter.rs
#[derive(Debug, Default)]
pub struct IssueFilter {
    pub statuses: Vec<Status>,          // empty = any
    pub types: Vec<IssueType>,          // empty = any
    pub priorities: Vec<Priority>,      // empty = any
    pub assignee: Option<String>,
    pub labels: Vec<Label>,             // must have ALL
    pub parent: Option<IssueId>,
    pub blocked: Option<bool>,          // Some(true) only blocked, Some(false) only unblocked
    pub text: Option<String>,           // lowercase needle for search
    pub limit: usize,                   // 0 = unlimited
}
impl Snapshot {
    pub fn select(&self, filter: &IssueFilter) -> Vec<Issue>;  // filter → sort_key → limit
}
```

Each command builds its own filter:

- `list`: `statuses = args.status`. If that is empty and `--all` is not given, use `NOT_CLOSED`.
- `ready`: `statuses = [Open]`, `blocked = Some(false)`.
- `search`: `text = Some(query.to_lowercase())`. Statuses are `NOT_CLOSED` unless `--all` is given.

```rust
// model/graph.rs
/// BFS from `start` to `goal`; returns [start, …, goal] (shortest), or None.
pub fn find_path(start: &IssueId, goal: &IssueId,
                 next: impl Fn(&IssueId) -> Vec<IssueId>) -> Option<Vec<IssueId>>;

impl Snapshot {
    /// Both exist, distinct, and blocker cannot reach `issue` via blocked_by (§3.2).
    pub fn check_dependency(&self, issue: &IssueId, blocker: &IssueId) -> Result<()>;
    /// Both exist, distinct, and parent's ancestor chain does not contain `child` (§3.3).
    pub fn check_parent(&self, child: &IssueId, parent: &IssueId) -> Result<()>;
}
```

`check_dependency` builds the cycle message as `issue -> blocker -> … -> issue`, which is `[issue] + find_path(blocker, issue)`. `check_parent` does the same over `parent` links. **Import reuses these two functions unchanged**, which is what "validated as for normal commands" (§5.15) means in this design.

---

## 4. Error design

```rust
// error.rs
pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no threads store found (run 'th init')")]
    NoStore,
    #[error("THREADS_DIR is not a threads store: {}", .0.display())]
    BadThreadsDir(PathBuf),
    #[error("store already exists at {}", .0.display())]
    StoreExists(PathBuf),
    #[error("store schema v{found} is newer than this th (v{supported})")]
    SchemaTooNew { found: usize, supported: usize },
    #[error("issue not found: {0}")]
    NotFound(String),                         // normalized input, e.g. "th-a3f9k"
    #[error("{0}")]
    Invalid(String),                          // field validation; message is complete
    #[error("{kind} would create a cycle: {}", join_path(.path))]
    Cycle { kind: CycleKind, path: Vec<IssueId> },
    #[error("{id} is claimed by {owner}")]
    Claimed { id: IssueId, owner: String },
    #[error("{0} is closed")]
    Closed(IssueId),
    #[error("{0} is already closed")]
    AlreadyClosed(IssueId),
    #[error("{0} is not closed")]
    NotClosed(IssueId),
    #[error("could not generate a unique issue id")]
    IdsExhausted,
    #[error("line {line}: {source}")]
    Import { line: usize, source: Box<Error> },
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy)]
pub enum CycleKind { Dependency, Parent }   // Display: "dependency" | "parent"

impl Error {
    pub fn invalid(message: impl Into<String>) -> Self { Self::Invalid(message.into()) }
    pub fn at_line(self, line: usize) -> Self { Self::Import { line, source: Box::new(self) } }
}
```

Exit-code mapping lives in one place:

```rust
// main.rs
fn main() -> ExitCode {
    let cli = cli::Cli::parse();                       // clap: usage error → exit 2, --help/--version → 0
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE                          // 1 for every runtime error
        }
    }
}

fn run(cli: cli::Cli) -> Result<()> {
    let context = Context::from_process()?;
    let output = commands::dispatch(cli.command, &context)?;
    let repr = repr::repr(&output, Format::from_json_flag(cli.json))?;
    write_stdout(&repr)                            // BrokenPipe → Ok(()) (`th export | head`)
}
```

Nothing reaches stdout until repr has succeeded, and stdout is written once. That satisfies "nothing on stdout on failure". `write_stdout` uses `io::stdout().lock().write_all` and treats `ErrorKind::BrokenPipe` as success.

---

## 5. Store / persistence

### 5.1 Public API (the entire persistence surface)

```rust
// store/mod.rs
pub struct Store { conn: rusqlite::Connection }

impl Store {
    /// `th init`: error if dir/threads.db exists; create dir (with parents), DB, schema, .gitignore.
    pub fn init(dir: &Path) -> Result<Self>;
    /// Open an existing store: pragmas, then schema version check / forward migration.
    pub fn open(dir: &Path) -> Result<Self>;
    /// Consistent read: one deferred transaction, loads every issue.
    pub fn read(&mut self) -> Result<Snapshot>;
    /// Unit of work: BEGIN IMMEDIATE → load → f(&mut snapshot) → save changed issues → COMMIT.
    /// Any Err from `f` rolls back (Transaction drop), so multi-ID commands are all-or-nothing.
    pub fn write<T>(&mut self, f: impl FnOnce(&mut Snapshot) -> Result<T>) -> Result<T>;
}
```

```rust
pub fn write<T>(&mut self, f: impl FnOnce(&mut Snapshot) -> Result<T>) -> Result<T> {
    let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.pragma_update(None, "defer_foreign_keys", true)?;   // insert order irrelevant (import)
    let before = load::load_snapshot(&tx)?;
    let mut after = before.clone();
    let value = f(&mut after)?;
    for issue in after.changed_since(&before) {
        save::save_issue(&tx, issue)?;
    }
    tx.commit()?;
    Ok(value)
}
```

Reasons for this design:

- **Concurrency:** load → decide → save all happen under the IMMEDIATE lock. Two agents claiming the same issue serialize; the second one sees the first's assignee and fails with `Claimed` (§5.7).
- **Clarity:** commands never call SQL. The rule "an issue is saved iff it changed" is written once.
- **Cost:** the store loads everything with 4 queries per command. That is fine for a local tracker with up to tens of thousands of issues. Read commands need full aggregates anyway, because the JSON shape includes labels, blocked_by, and comments.

### 5.2 Discovery (`store/discover.rs`)

```rust
pub const STORE_DIR_NAME: &str = ".threads";
pub const DB_FILE_NAME: &str = "threads.db";

/// §2.2. `threads_dir` is the non-empty $THREADS_DIR, already made absolute.
pub fn find_store_dir(cwd: &Path, threads_dir: Option<&Path>) -> Result<PathBuf>;
/// §5.1 target: $THREADS_DIR, else cwd/.threads.
pub fn init_dir(cwd: &Path, threads_dir: Option<&Path>) -> PathBuf;
```

- Walk up with `cwd.ancestors()` and return the first `a/.threads` where `a/.threads/threads.db` is a file.
- If `THREADS_DIR` is set but has no `threads.db`, fail with `Error::BadThreadsDir`.
- `Context` makes `THREADS_DIR` absolute with `std::path::absolute`, which does not resolve symlinks. `cwd` comes from `env::current_dir()`.

### 5.3 Schema and migrations (`store/schema.rs`)

```rust
const MIGRATIONS: &[&str] = &[include_str!("migrations/0001_initial.sql")];
pub const SCHEMA_VERSION: usize = MIGRATIONS.len();   // 1

pub fn configure(conn: &Connection) -> Result<()>;    // foreign_keys=ON, busy_timeout(5s), journal_mode=WAL
pub fn migrate(conn: &mut Connection) -> Result<()>;
```

- `configure`: use `conn.busy_timeout(Duration::from_secs(5))` and `pragma_update(None, "foreign_keys", true)`. For journal mode use `pragma_update_and_check(None, "journal_mode", "WAL", …)`, because that pragma returns a row.
- `migrate`:
  1. Read `user_version`.
  2. If it is greater than `SCHEMA_VERSION`, fail with `SchemaTooNew`.
  3. If it equals `SCHEMA_VERSION`, return without taking a write lock. This is the hot path for read commands.
  4. Otherwise open an IMMEDIATE tx and **re-read** the version (another process may have migrated in the meantime). Run `MIGRATIONS[version..]`, setting `user_version` to `index + 1` after each one, then commit.
- `init` is just `configure` plus `migrate` on a fresh file (version 0 → 1). There is no separate create path.
- The `.sql` file holds the §7 DDL verbatim, except the `PRAGMA user_version` line. The version number lives only in Rust (`index + 1`).

### 5.4 Load and save SQL

`load.rs` runs 4 statements and assembles the aggregates in Rust:

```rust
const SELECT_ISSUES:   &str = "SELECT id, title, description, status, type, priority, assignee, parent, created_at, updated_at, closed_at, close_reason FROM issues";
const SELECT_LABELS:   &str = "SELECT issue_id, label FROM labels";
const SELECT_DEPS:     &str = "SELECT issue_id, blocker_id FROM deps";
const SELECT_COMMENTS: &str = "SELECT issue_id, author, body, created_at FROM comments ORDER BY id";

pub fn load_snapshot(conn: &Connection) -> Result<Snapshot>;
fn issue_from_row(row: &Row) -> Result<Issue>;   // parses TEXT columns with the model FromStr impls
```

Corrupt values in the DB, such as a bad status string, become `Error::Invalid` through the same parsers.

`save.rs` writes one aggregate:

```rust
const UPSERT_ISSUE: &str = "INSERT INTO issues (...) VALUES (?1, …, ?12)
                            ON CONFLICT(id) DO UPDATE SET title = excluded.title, …";
const DELETE_LABELS:   &str = "DELETE FROM labels WHERE issue_id = ?1";
const INSERT_LABEL:    &str = "INSERT INTO labels (issue_id, label) VALUES (?1, ?2)";
const DELETE_DEPS:     &str = "DELETE FROM deps WHERE issue_id = ?1";
const INSERT_DEP:      &str = "INSERT INTO deps (issue_id, blocker_id) VALUES (?1, ?2)";
const DELETE_COMMENTS: &str = "DELETE FROM comments WHERE issue_id = ?1";
const INSERT_COMMENT:  &str = "INSERT INTO comments (issue_id, author, body, created_at) VALUES (?1, ?2, ?3, ?4)";

pub fn save_issue(conn: &Connection, issue: &Issue) -> Result<()>;
```

Use **UPSERT, never `INSERT OR REPLACE`**. REPLACE deletes the row, which cascades to labels and comments and breaks the non-cascading `deps.blocker_id` foreign key. Child rows are replaced wholesale. Comment order is the `Vec` order, which keeps the AUTOINCREMENT ids monotonic, so `ORDER BY id` reproduces it.

Timestamps are stored as their `Display` string. The format is fixed-width UTC, so lexicographic order is chronological order.

### 5.5 Decisions summary

| Concern | Decision |
|---|---|
| Transactions | Reads use a deferred tx (WAL snapshot). Writes use `BEGIN IMMEDIATE` via `Store::write`. Every command uses exactly one. |
| Stdin | Read **before** opening the write tx, so the lock is never held while waiting on input. |
| ID generation | `snapshot.unique_id(IssueId::random)` runs inside the write tx: in-memory collision check, 10 attempts, then `IdsExhausted`. |
| Cycle detection | Pure BFS in `model/graph.rs` over the snapshot. |
| Ready/blocked | **Computed in Rust** over the snapshot (`Snapshot::is_blocked`), not SQL. One implementation serves `ready`, `list --blocked`, and the `show` relations, and it is unit-testable. No dynamic SQL builder is needed. Unicode-correct search comes for free (SQLite `LIKE` is ASCII-only for case folding). |
| Import atomicity | Parse all lines first (no lock). Then one `write` merges into the snapshot, runs graph checks, and saves. Any error rolls back. |
| Foreign keys | `defer_foreign_keys = ON` inside writes, so an issue may reference another issue saved later in the same transaction. Rust has already validated the references; the foreign keys are a backstop. |

---

## 6. Command layer

### 6.1 Shape

Each command is one file exposing `pub fn run(...) -> Result<Output>`. Parameters always come in the order **`store, context, args`**, leaving out any the command does not need. Each command follows three phases:

1. **Parse inputs** (no lock): CLI strings become domain values via `commands/input.rs`, and stdin is read here.
2. **Transact**: `store.read()` or `store.write(|snapshot| …)`.
3. **Return `Output`**: data only.

```rust
// commands/mod.rs
pub fn dispatch(command: Command, context: &Context) -> Result<Output> {
    match command {
        Command::Init => init::run(context),
        Command::Where => r#where::run(context),
        Command::Agents => Ok(agents::run()),
        Command::Create(args) => create::run(&mut open_store(context)?, context, args),
        Command::Show(args) => show::run(&mut open_store(context)?, args),
        Command::List(args) => list::run(&mut open_store(context)?, args),
        Command::Ready(args) => ready::run(&mut open_store(context)?, args),
        Command::Search(args) => search::run(&mut open_store(context)?, args),
        Command::Update(args) => update::run(&mut open_store(context)?, context, args),
        Command::Close(args) => close::run(&mut open_store(context)?, args),
        Command::Reopen(args) => reopen::run(&mut open_store(context)?, args),
        Command::Dep(args) => dep::run(&mut open_store(context)?, args),
        Command::Comment(args) => comment::run(&mut open_store(context)?, context, args),
        Command::Export => export::run(&mut open_store(context)?),
        Command::Import => import::run(&mut open_store(context)?),
    }
}

fn open_store(context: &Context) -> Result<Store> {
    Store::open(&discover::find_store_dir(&context.cwd, context.threads_dir.as_deref())?)
}
```

```rust
// commands/input.rs
pub fn parse_id(input: &str) -> Result<IssueId>;                       // IssueId::from_input
pub fn parse_ids(inputs: &[String]) -> Result<Vec<IssueId>>;
pub fn parse_unique_ids(inputs: &[String]) -> Result<Vec<IssueId>>;    // dedupe, keep first-seen order
pub fn parse_labels(inputs: &[String]) -> Result<Vec<Label>>;
pub fn parse_optional_id(input: &str) -> Result<Option<IssueId>>;      // "" → None (update --parent "")
pub fn non_empty(value: String) -> Option<String>;                     // "" → None (assignee, reason)
```

```rust
// context.rs
pub struct Context { pub cwd: PathBuf, pub threads_dir: Option<PathBuf>, pub actor: String }
impl Context {
    pub fn from_process() -> Result<Self>;   // THREADS_ACTOR → USER → "unknown"; empty vars count as unset
    /// `-` reads all of stdin (one trailing newline stripped); anything else is returned unchanged.
    pub fn read_text(&self, value: String) -> Result<String>;
}
```

### 6.2 Output (format-independent result)

```rust
// output.rs
pub enum Output {
    Initialized(PathBuf),                          // init
    StorePath(PathBuf),                            // where
    Created(Issue),                                // create
    Listed(Vec<Issue>),                            // list, ready, search
    Shown(Vec<IssueDetail>),                       // show
    Changed { message: String, issue: Issue },     // update, dep add/rm, comment
    ChangedEach { verb: &'static str, issues: Vec<Issue> }, // close ("Closed"), reopen ("Reopened")
    Imported(ImportSummary),                       // import
    Exported(Vec<Issue>),                          // export (format-independent)
    Snippet(&'static str),                         // agents (format-independent)
}

#[derive(Debug, Serialize)]
pub struct ImportSummary { pub added: usize, pub updated: usize }
```

### 6.3 Per-command notes

| Command | Tx | Body |
|---|---|---|
| `init` | n/a | `Store::init(&init_dir(...))` → `Initialized(dir)` |
| `create` | write | parse `NewIssue` (title, `-d` via `read_text`, labels split by clap delimiter, parent/blocked-by IDs). In tx: `require` parent and each blocker; `unique_id`; `into_issue(id, now)`; `insert`. → `Created` |
| `show` | read | `parse_ids` (keep duplicates and order) → `snapshot.detail(id)` each → `Shown` |
| `list` | read | build `IssueFilter`; `--parent` must `require` → `Listed(select)` |
| `ready` | read | filter `{statuses:[Open], blocked:Some(false), …}` → `Listed` |
| `search` | read | filter with `text` → `Listed` |
| `update` | write | `UpdateArgs` → `IssuePatch` + `claim: bool`. In tx: `check_parent` if setting a parent; `modify(id, now, |i| { i.apply(&patch)?; if claim { i.claim(actor)? } Ok(()) })` → `Changed { "Updated {id}" }` |
| `close` | write | `parse_unique_ids`; in tx for each: `modify(.., |i| i.close(reason.clone(), now))` → `ChangedEach{"Closed"}` |
| `reopen` | write | same as close, with `Issue::reopen` → `ChangedEach{"Reopened"}` |
| `dep add` | write | `check_dependency`; `modify(|i| { i.blocked_by.insert(b); Ok(()) })` → `Changed { "{id} blocked by {b}" }` |
| `dep rm` | write | `require` both; `modify(|i| { i.blocked_by.remove(&b); Ok(()) })` → `Changed { "{id} no longer blocked by {b}" }` |
| `comment` | write | body = `text` or stdin if absent or `-`; `Comment::new(actor, body, now)?` **before** tx; in tx `modify(|i| { i.comments.push(c); Ok(()) })` → `Changed { "Commented on {id}" }` |
| `where` | n/a | `find_store_dir` → `StorePath` |
| `export` | read | `Exported(snapshot.issues().cloned().collect())` (BTreeMap ⇒ id order) |
| `import` | write | see below |
| `agents` | n/a | `Snippet(include_str!("agents.md"))` |

`import.rs` is split into small functions:

```rust
pub fn run(store: &mut Store) -> Result<Output> {
    let records = parse_records(&read_stdin()?)?;          // Vec<Record>, no lock held
    let summary = store.write(|snapshot| {
        let summary = merge(snapshot, &records);
        check_references(snapshot, &records)?;
        Ok(summary)
    })?;
    Ok(Output::Imported(summary))
}

struct Record { line: usize, issue: Issue }

fn parse_records(input: &str) -> Result<Vec<Record>>;      // skips blank lines; 1-based line numbers
fn parse_record(text: &str) -> Result<Issue>;              // from_str::<Value> → from_value::<Issue> → check_invariants
fn merge(snapshot: &mut Snapshot, records: &[Record]) -> ImportSummary; // in order; later duplicate wins
fn check_references(snapshot: &Snapshot, records: &[Record]) -> Result<()>;
// for each record (line order): parent → check_parent, each blocker → check_dependency; errors .at_line(line)
```

Why two-step parsing: `serde_json::from_value` errors carry no position (line 0), so their `Display` is the bare message. That yields `line 12: unknown status "blocked"` exactly. A JSON syntax error comes from `from_str::<Value>` and formats as `line N: invalid JSON: <serde message>`.

### 6.4 CLI definitions (sketch)

```rust
#[derive(Parser)]
#[command(name = "th", version, about = "Minimal local issue tracker")]
pub struct Cli {
    /// Machine-readable output
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    Init, Create(CreateArgs), Show(ShowArgs), List(ListArgs), Ready(ReadyArgs),
    Search(SearchArgs), Update(UpdateArgs), Close(CloseArgs), Reopen(ReopenArgs),
    Dep(DepArgs), Comment(CommentArgs), Where, Export, Import, Agents,
}

#[derive(Args)]
pub struct CreateArgs {
    pub title: String,
    #[arg(short, long)] pub description: Option<String>,
    #[arg(short = 't', long = "type", default_value = "task")] pub issue_type: IssueType,
    #[arg(short, long, default_value = "2")] pub priority: Priority,
    #[arg(short, long)] pub assignee: Option<String>,
    #[arg(short, long = "label", value_delimiter = ',')] pub labels: Vec<String>,
    #[arg(long)] pub parent: Option<String>,
    #[arg(long = "blocked-by")] pub blocked_by: Vec<String>,
}

#[derive(Args)]
#[command(group(ArgGroup::new("change").required(true).multiple(true).args([
    "title", "description", "status", "issue_type", "priority", "assignee",
    "parent", "add_labels", "remove_labels", "claim",
])))]
pub struct UpdateArgs {
    pub id: String,
    #[arg(long)] pub title: Option<String>,
    #[arg(short, long)] pub description: Option<String>,
    #[arg(short, long)] pub status: Option<Status>,
    #[arg(short = 't', long = "type")] pub issue_type: Option<IssueType>,
    #[arg(short, long)] pub priority: Option<Priority>,
    #[arg(short, long)] pub assignee: Option<String>,
    #[arg(long)] pub parent: Option<String>,
    #[arg(long = "add-label", value_delimiter = ',')] pub add_labels: Vec<String>,
    #[arg(long = "remove-label", value_delimiter = ',')] pub remove_labels: Vec<String>,
    #[arg(long, conflicts_with_all = ["status", "assignee"])] pub claim: bool,
}

#[derive(Args)] pub struct ShowArgs { #[arg(required = true)] pub ids: Vec<String> }
#[derive(Args)] pub struct CloseArgs { #[arg(required = true)] pub ids: Vec<String>,
                                       #[arg(short, long)] pub reason: Option<String> }
#[derive(Args)] pub struct DepArgs { #[command(subcommand)] pub action: DepAction }
#[derive(Subcommand)] pub enum DepAction { Add(DepEdge), Rm(DepEdge) }
#[derive(Args)] pub struct DepEdge { pub id: String, pub blocker: String }
#[derive(Args)] pub struct CommentArgs { pub id: String, pub text: Option<String> }
// ListArgs, ReadyArgs, SearchArgs: Vec<Status>/Vec<IssueType>/Vec<Priority>, labels with
// value_delimiter=',', `#[arg(short = 'n', long, default_value_t = 0)] limit: usize`.
```

Usage errors come from the `ArgGroup` (an update with no flags) and `conflicts_with_all` (`--claim` with `-s`/`-a`). Clap handles both, so they exit 2.

---

## 7. Repr

```rust
// repr/mod.rs
#[derive(Clone, Copy)] pub enum Format { Text, Json }
pub fn repr(output: &Output, format: Format) -> Result<String> {
    match (output, format) {
        (Output::Exported(issues), _) => json::repr_jsonl(issues),
        (Output::Snippet(snippet), _) => Ok((*snippet).to_owned()),
        (output, Format::Text) => Ok(text::repr_output(output)),
        (output, Format::Json) => json::repr_output(output),
    }
}
```

Every repr string is either empty, which happens only for an empty text listing, or ends with `\n`.

### 7.1 Text (`repr/text.rs`)

```rust
pub fn repr_output(output: &Output) -> String;
pub fn repr_issue_line(issue: &Issue) -> String {
    format!("{}  P{}  {:<11}  {:<7}  {}",
        issue.id, issue.priority, issue.status, issue.issue_type, issue.title)
}
pub fn repr_detail(detail: &IssueDetail) -> String;   // header_lines + body_sections
fn header_lines(detail: &IssueDetail) -> Vec<String>;
fn relation_lines(label: &str, refs: &[IssueRef]) -> impl Iterator<Item = String>; // "blocked by: th-x (open) Title"
fn closed_line(issue: &Issue) -> Option<String>;        // "closed: <secs>" + " (<reason>)" if any
fn body_sections(issue: &Issue) -> Vec<String>;         // description (trim_end), then "-- author, <secs>\n<body>"
```

Detail block assembly:

- Header lines, in order: `"{id}  {title}"`, then `"status: {s}   type: {t}   priority: P{p}   assignee: {a|-}"`, then optional `parent:`, then optional `labels: a, b`, then one line per relation for `blocked by:`, `blocks:`, and `children:`, then `"created: {secs}   updated: {secs}"`, then optional `closed:`.
- Each body section is preceded by one blank line: the description if non-empty, then each comment oldest first. Comment bodies are trimmed at the end.
- `show` joins multiple blocks with `"\n\n"`.

The other text outputs:

- `Initialized(p)` → `Initialized threads store at {p}`
- `StorePath(p)` → `{p}`
- `Created(i)` → `{id}`
- `Changed{message}` → `{message}`
- `ChangedEach{verb, issues}` → `{verb} {id}`, one line per issue
- `Imported(s)` → `Imported {a+u} issues ({a} added, {u} updated)`

### 7.2 JSON (`repr/json.rs`)

```rust
pub fn repr_output(output: &Output) -> Result<String>;
pub fn repr_jsonl(issues: &[Issue]) -> Result<String>;   // one compact object per line

#[derive(Serialize)] struct PathDocument<'a> { path: &'a Path }
```

| Output | JSON document |
|---|---|
| `Initialized`, `StorePath` | `{"path": "<dir>"}` |
| `Created`, `Changed` | Issue object |
| `Listed`, `ChangedEach` | `[Issue, …]` |
| `Shown` | `[detail.issue, …]` (relations are text-only per §6.3) |
| `Imported` | `{"added": A, "updated": U}` |

The Issue object is `serde_json::to_string(&issue)`. Key order comes from `Issue`'s field order. `null` appears for every `None` because no field uses `skip_serializing_if`. `labels` and `blocked_by` are sorted because they are BTreeSets.

All JSON is compact (single line) plus a newline. The rationale is in §11 of this plan.

---

## 8. Naming conventions

| Thing | Convention | Examples |
|---|---|---|
| Modules and files | singular noun, snake_case; command files named exactly after the command | `issue.rs`, `snapshot.rs`, `dep.rs`, `where.rs` |
| Types | UpperCamelCase nouns, no `Th`/`Threads` prefix | `IssueId`, `IssuePatch`, `IssueFilter`, `Snapshot` |
| Clap structs | `{Command}Args`; nested subcommand enum `{Command}Action` | `CreateArgs`, `DepAction` |
| Enums | variants are domain words | `Status::InProgress`, `CycleKind::Parent` |
| Command entry point | `pub fn run` in every command module | `create::run` |
| Parsing (text → domain) | `FromStr` / `parse_*` / `from_input` | `parse_labels`, `IssueId::from_input` |
| DB reads | `load_*` | `load_snapshot` |
| DB writes | `save_*` (always an upsert) | `save_issue` |
| In-memory lookup | `get` → `Option`, `require` → `Result` (NotFound) | `snapshot.require(&id)` |
| Search | `find_*` → `Option` | `find_path` |
| Validation | `check_*` → `Result<()>` | `check_dependency`, `check_invariants` |
| Predicates | `is_*` / `has_*` / verb-phrase `bool` | `is_blocked`, `mentions` |
| Text production | `repr_*` → `String` | `repr_issue_line` |
| Process input | `read_*` | `read_stdin`, `read_text` |
| Mutation of aggregate | plain verbs on `Issue` | `close`, `reopen`, `claim`, `apply` |
| Constants | SCREAMING_SNAKE, noun | `DB_FILE_NAME`, `SCHEMA_VERSION`, `MAX_ID_ATTEMPTS` |
| SQL constants | `VERB_NOUN`, living in the file that uses them | `SELECT_ISSUES`, `UPSERT_ISSUE`, `DELETE_LABELS` |
| Migration files | `store/migrations/NNNN_description.sql` | `0001_initial.sql` |
| Variables | full words, never abbreviate domain terms | `issue`, `blocker`, `snapshot`, `context` (not `ctx`, `iss`, `snap`) |
| Unit tests | `#[cfg(test)] mod tests` at file bottom; `fn <subject>_<behavior>[_when_<condition>]` | `claim_fails_when_claimed_by_other_actor` |
| Integration tests | one module per command; `fn <command>_<behavior>[_when_<condition>]` | `close_changes_nothing_when_any_id_unknown` |

Further rules:

- **Function length:** aim for ≤ 25 lines. The hard cap is 40, enforced by clippy `too_many_lines`. A function that needs a comment to explain its sections should be split.
- **File length:** ≤ 200 lines excluding tests.
- **One level of abstraction per function.** For example, `import::run` reads like the spec.
- No `unwrap`/`expect` outside tests.
- No `pub` beyond what the layer table requires. Prefer `pub(crate)` only where needed; it is a bin crate, so plain `pub` inside private modules is fine.
- No comments restating code. Doc comments go only on public items whose spec section is not obvious; cite the § number.

---

## 9. Testing strategy

### 9.1 Unit tests (inside modules; no process, no filesystem except `store`)

| Module | Key cases |
|---|---|
| `id` | strict parse accepts `th-a3f9k`, rejects uppercase/4 chars/bad charset; `from_input` lowercases, adds prefix, malformed → NotFound with normalized text; `random` yields valid ids |
| `fields` | every Status/IssueType round-trips through `as_str`/`FromStr`; unknown → exact message; Priority accepts `0`..`4`, `P0`..`P4`, rejects `5`, `P5`, `-1`; `{:<11}` padding works |
| `text` | Title trims, rejects blank, 500 ok / 501 rejected (chars, not bytes); Label rejects empty, space, tab, comma |
| `timestamp` | `now` has exactly 6 fractional digits; Display/FromStr round trip; `+02:00` input normalized to `Z`; `format_seconds` |
| `issue` | JSON key order equals spec list; nulls present; deny unknown key; missing nullable key rejected; `check_invariants` cases; `mentions` is case-insensitive over all three sources |
| `lifecycle` | close/reopen rules; claim: open→in_progress, already-held no-op equality, other owner → `Claimed`, closed → `Closed`; `set_status(Closed)` rejected; status change on closed rejected |
| `patch` | each field applies; assignee/parent clear; add/remove label idempotent |
| `snapshot` | `is_blocked` with open/in_progress/closed blockers; in_progress never ready; closed never blocked; `modify` touches only on change; `unique_id` retries on collision and errors after 10 (deterministic fake generator); `detail` relations |
| `filter` | each filter dimension; labels AND; sort order priority → created_at → id; limit 0 = all |
| `graph` | `find_path` shortest; dependency cycle message text; parent cycle; self-dep / self-parent messages |
| `store` (in-memory or tempdir) | init then open; save → load round trip equals; upsert replaces labels/deps/comments; `SchemaTooNew` when `user_version = 2`; discover walk-up from nested dir; `THREADS_DIR` precedence and bad-dir error |
| `repr::text` | issue line exact string; detail block with all optional lines present and absent; description omitted when empty |
| `repr::json` | compact single line; `Shown` formats bare issues; JSONL newline-terminated |

### 9.2 Integration tests (`tests/cli/`, real binary)

```rust
// tests/cli/sandbox.rs
pub struct Sandbox { dir: tempfile::TempDir }
pub struct Run { pub stdout: String, pub stderr: String, pub code: i32 }

impl Sandbox {
    pub fn new() -> Self;                                   // tempdir + `th init` via THREADS_DIR
    pub fn uninitialized() -> Self;
    pub fn command(&self) -> std::process::Command;         // env!("CARGO_BIN_EXE_th"), THREADS_DIR, THREADS_ACTOR=tester, cwd=tempdir
    pub fn run(&self, args: &[&str]) -> Run;
    pub fn run_with_stdin(&self, args: &[&str], stdin: &str) -> Run;
    pub fn create(&self, title: &str, flags: &[&str]) -> String;   // returns id
    pub fn json(&self, args: &[&str]) -> serde_json::Value;        // prepends --json, asserts code 0
}
impl Run {
    pub fn success(self) -> Self;                           // assert code 0 && stderr empty
    pub fn failure(self, code: i32, stderr: &str) -> Self;  // assert stdout empty
}
```

Key cases per command:

- **init:** creates `threads.db` and a `.gitignore` containing `*`. Text and JSON path output. Second init fails with `store already exists at …` and exit 1. Without `THREADS_DIR` it creates `./.threads`. A missing `THREADS_DIR` is created with parents.
- **discovery / errors:** no store → exact message, exit 1. Walk-up from a nested subdirectory works. A bad `THREADS_DIR` is reported. Unknown flag → exit 2 with empty stdout. `--json` works both before and after the subcommand. `--version` exits 0.
- **create:** stdout is exactly `th-xxxxx\n`. Defaults are verified through JSON. `-p P1`, `-l a,b -l c`, `-d -` from stdin, `--parent` and `--blocked-by` resolve. Unknown parent → `issue not found`. Blank title → exit 1. `-t nope` → exit 2.
- **show:** detail-block golden test with every line kind. JSON array preserves argument order. `A3F9K` and `a3f9k` resolve. One unknown ID → exit 1 with no stdout.
- **list:** hides closed by default. `--all`. `-s closed` overrides. Each filter. Labels AND. `--blocked`. `-n`. Sort order across priorities and creation. Empty → no output and exit 0; JSON `[]`.
- **ready:** excludes in_progress, blocked, and closed. A closed blocker unblocks. A child of a blocked parent is still ready.
- **search:** case-insensitive hits in the title, description, and comment body. `--all`.
- **update:** each flag. No flags → exit 2. `--claim -s open` → exit 2. `-s closed` → exit 1. `-s open` on closed → exit 1. `-a ""` and `--parent ""` clear. Parent cycle rejected. `updated_at` is bumped on change and left alone on a pure no-op.
- **close / reopen:** multi-ID. Already closed → error and no partial change; verify the other ID is still open. Reason is set, and cleared on reopen. Closing a blocked issue or one with open children is allowed. Output has one line per ID.
- **dep:** add, then JSON shows `blocked_by`. Adding a duplicate is a no-op with exit 0. Self → error. Cycle message exactly `dependency would create a cycle: A -> B -> A`. Removing an absent dependency is a no-op. Unknown ID → not found.
- **comment:** positional text. Stdin when the text is omitted or `-`. Blank → exit 1. The author comes from `THREADS_ACTOR`, falls back to `USER`, then to `unknown` (clear both variables).
- **where / agents:** absolute path, plus JSON. `agents` is byte-identical to §8 and works with no store.
- **export / import:**
  - Export is id-sorted JSONL and includes closed issues.
  - **Round trip:** a fully populated store (labels, deps, parents, comments, closed issue with reason) goes `export → import` into a **fresh** store, then `export` again; the bytes must be identical. Also `export | import` into the same store reports `N updated` and leaves the export unchanged.
  - Bad status on line 2 → `error: line 2: unknown status "blocked"`, nothing changed.
  - Dangling `blocked_by` → error with that line number, and a full rollback (an earlier valid line was not inserted).
  - Cycle across two imported lines → rejected.
  - Blank lines skipped. Missing key rejected. Unknown key rejected.
  - Counts in text and JSON.
- **concurrency:** spawn 8 `th update ID --claim` processes with distinct actors. Exactly one exits 0, the rest exit 1 with `is claimed by`, and the final assignee is the winner. Spawn 20 parallel `create`s: all exit 0, and there are 20 distinct IDs in `list --json`.

Note for path assertions: on macOS the temp directory lives under `/var/…`, which is a symlink to `/private/var/…`. Compare paths after `fs::canonicalize` on both sides.

---

## 10. Build order (each milestone compiles, passes clippy `-D warnings`, and adds tests)

1. **Skeleton.** `Cargo.toml` (deps + lints), `clippy.toml`, `rustfmt.toml`, `error.rs`, `main.rs` with `run()` and exit-code mapping, `cli.rs` with all 15 commands and their args, and `commands::dispatch` returning `Error::invalid("not implemented")`. Test: `--help`, `--version`, a bad flag exits 2.
2. **Value types.** `model/{id, fields, text, timestamp}.rs` plus the `serde_via_str!` macro, with full unit tests.
3. **Aggregate.** `model/{issue, lifecycle, patch}.rs`: serde shape, `check_invariants`, transitions. Unit tests include the JSON key order.
4. **Snapshot and queries.** `model/{snapshot, filter, graph}.rs`, unit-tested with hand-built issues.
5. **Store.** `store/{schema, discover, load, save, mod}.rs` plus the migration file. Unit tests: init/open, round trip, upsert replacement, schema-too-new, discovery.
6. **Output and repr.** `output.rs` and `repr/{mod, text, json}.rs`, with golden-string unit tests.
7. **Context and the first commands.** `context.rs`, `commands/input.rs`, then `init`, `where`, `agents`. Add `tests/cli/sandbox.rs` and the first integration tests.
8. **create and show.**
9. **list, ready, search.**
10. **update** (including claim).
11. **close and reopen.**
12. **dep add/rm and comment.**
13. **export and import**, including the round-trip tests.
14. **Hardening.** Concurrency tests, BrokenPipe handling, a pass over the naming table, `wc -l src/**/*.rs` budget check (target about 2,000 production lines), and a final clippy pedantic pass.

Approximate production-line budget:

| Area | Lines |
|---|---|
| model | ≈ 800 |
| store | ≈ 330 |
| commands | ≈ 550 |
| repr | ≈ 200 |
| cli | ≈ 180 |
| main + error + context + output | ≈ 170 |
| **Total** | **≈ 2,230** (tests are extra) |

---

## 11. Spec ambiguities and resolutions

1. **Exit 1 vs 2 for bad values.** Closed vocabularies (status, type, priority) are parsed by clap and exit 2. Open text and IDs are validated by `th` and exit 1, which matches "validation → 1". `update -s closed` parses fine, so the domain rejects it with exit 1: `error: use 'th close' to close an issue`.
2. **Malformed ID input** (e.g. `th-!!`) becomes `issue not found: th-!!` with exit 1. §4 says multi-ID commands exit 1 for any invalid ID.
3. **`update -s in_progress` on a closed issue.** §5.7 only forbids `-s open`, but allowing this would break `closed_at ⇔ closed`. Any status change on a closed issue is rejected: `th-x is closed`. Non-status fields on a closed issue may still be edited.
4. **`updated_at` on no-ops.** It is bumped **iff the aggregate actually changed**. Examples of no-ops: adding an existing dep, removing an absent label, claiming an issue the actor already holds, setting the same title. Exit code and output are unchanged.
5. **Duplicate IDs in arguments.** `close` and `reopen` dedupe, keeping first-seen order. Otherwise the second occurrence would fail with "already closed". `show` keeps duplicates, because the spec says "in argument order".
6. **`--claim` semantics.** It succeeds when the assignee is null or equals the actor, and the result is always `assignee = actor` plus `in_progress`. It is a pure no-op only when both already hold.
7. **Stdin text.** `-` reads all of stdin and strips exactly one trailing `\n`, so `echo x | th comment ID` stores `x`. Other values are verbatim. Titles are stored trimmed. Descriptions are verbatim.
8. **Empty strings.** `-a ""` on create means unassigned, and on update it clears. `-r ""` means no reason. Import rejects `""` for `assignee` (use `null`); that keeps exactly one representation, and export never produces `""`.
9. **Comma-separated labels** are accepted on every label flag (`create -l`, `list/ready -l`, `update --add-label/--remove-label`), not only on create. Labels cannot contain commas, so this cannot be ambiguous, and every flag behaves the same.
10. **`ready -t`** is repeatable, like `list -t`. It is the same type and parsing.
11. **JSON formatting.** It is compact, one line, newline-terminated, for every `--json` output and for JSONL. That gives one serializer path. The pretty example in §6.2 shows the shape, not whitespace.
12. **Import strictness.** Every key must be present (nullable keys as `null`), and unknown keys are rejected (`deny_unknown_fields`). Timestamps accept any RFC 3339 value and are normalized to UTC microseconds. Duplicate IDs within one import apply in order, so the later line wins; it counts as added then updated.
13. **"First offending line".** Parsing and field validation run over all lines first, then reference and cycle checks run in line order. A syntax error on line 20 is therefore reported before a dangling reference on line 3. Both are reported with their own line number, and the import is still all-or-nothing.
14. **Import invariants.** `closed_at` must be non-null iff `status = closed`. `close_reason` must be null unless closed. Comment bodies must be non-blank. Self-dependency and self-parent are rejected by the shared `check_dependency`/`check_parent`.
15. **`dep rm` with unknown IDs.** Both IDs must exist, otherwise not found with exit 1. Only a missing *edge* is a no-op.
16. **`list --parent <unknown>`** fails with not found and exit 1, following the rule that every command taking an ID resolves it.
17. **Detail block details.**
    - Multiple blockers, dependents, or children produce one line each, repeating the prefix (`blocked by: …`).
    - All three relation lists are ordered by id ascending.
    - `labels:` joins with `", "`.
    - Timestamps show second precision, as in the example.
    - `closed:` appends ` (reason)` only when a reason exists.
    - Description and comment bodies are `trim_end`-ed, and each section is preceded by one blank line.
18. **`agents --json` and `export --json`.** The output is identical to the plain output; it is a fixed document.
19. **Store paths.** `$THREADS_DIR` is made absolute with `std::path::absolute`, which keeps symlinks. `where` and `init` print that absolute directory. `store already exists at <path>` prints the store **directory**.
20. **Priority input case.** `P2` and `p2` are both accepted, matching the case-insensitive ID input.
21. **Empty environment variables.** An empty `THREADS_ACTOR` or `USER` counts as unset, the same as `THREADS_DIR` (§2.2).
22. **Output on `EPIPE`.** A broken stdout pipe (e.g. `th export | head -1`) exits 0 silently.

---

### Critical Files for Implementation

- /Users/connor/Projects/Threads/THREADS.md (authoritative spec)
- /Users/connor/Projects/Threads/src/store/mod.rs (unit-of-work `Store::write`, BEGIN IMMEDIATE, saves only changed issues)
- /Users/connor/Projects/Threads/src/model/snapshot.rs (in-memory domain: lookup, `modify`, blocked/ready, details)
- /Users/connor/Projects/Threads/src/model/issue.rs (Issue/Comment serde shape = the JSON contract, invariants)
- /Users/connor/Projects/Threads/src/commands/import.rs (all-or-nothing import reusing `check_dependency`/`check_parent`)
- /Users/connor/Projects/Threads/src/repr/text.rs (§6.1 line and §6.3 detail block)

