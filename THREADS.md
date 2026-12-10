# Threads (`th`) — Product Functionality Specification

Threads is a minimal, local, dependency-aware issue tracker for humans and
coding agents, written in Rust. It is a deliberately reduced take on
[beads_rust](https://github.com/Dicklesworthstone/beads_rust) (`br`): it keeps the core loop that agents actually
use — **find ready work → claim it → close it** — and drops everything else.

## 1. Design principles

1. **Minimal surface.** 15 commands. Every feature must justify itself against
   "could the user do this with a pipe instead?"
2. **Composable.** Text output is line-oriented; `--json` output is stable and
   uses one issue shape everywhere. `th` writes files only inside its own store;
   anything else (AGENTS.md, backups, git) is the user's shell redirection.
3. **One source of truth.** A single SQLite database. JSONL exists only as an
   explicit `th export` / `th import` stream, never as a second store that must
   be kept in sync.
4. **No git, no network, no daemons.** `th` never runs `git`, never touches
   files outside its store, and holds no state between invocations.

## 2. The store

### 2.1 Layout

```
.threads/
  threads.db     # SQLite database — the only source of truth
  .gitignore     # contains a single line: *
```

SQLite may create its own `threads.db-wal` / `threads.db-shm` sidecars; the
`.gitignore` covers them. There are no config files, lock files, or metadata
files.

The store is **local-only**: `th init` writes a `.gitignore` that ignores the
whole directory. To back up, share, or move issues, use `th export` / `th import`
(§5.14–5.15).

### 2.2 Discovery

Every command except `init` resolves the store as follows (first match wins):

1. `$THREADS_DIR`, if set and non-empty. It must name an existing directory
   containing `threads.db`; otherwise error.
2. Walk up from the current working directory; the first ancestor (including
   cwd) containing a `.threads/` directory with `threads.db` in it is used.
3. Otherwise exit 1 with: `error: no threads store found (run 'th init')`.

There is no `--db` flag, no redirect files, and no git-worktree detection.

### 2.3 Private / out-of-repo stores (composition, not a feature)

To keep a repo's store outside the working tree and shared across git
worktrees, wrap `th` in a shell script that sets `THREADS_DIR` (this is exactly
how the author's existing `br` shim works):

```sh
#!/bin/sh
# ~/bin/th — wrapper; the real binary is ~/.cargo/bin/th
if [ -z "$THREADS_DIR" ]; then
  common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)
  if [ -n "$common" ]; then
    store="$HOME/.local/share/threads/$(printf '%s' "${common%/.git}" | tr '/' '-')"
    [ -d "$store" ] && export THREADS_DIR="$store"
  fi
fi
exec "$HOME/.cargo/bin/th" "$@"
```

Opting a repo in is then `mkdir -p <store> && THREADS_DIR=<store> th init`.

## 3. Data model

### 3.1 Issue

| Field          | Type                 | Default  | Notes |
|----------------|----------------------|----------|-------|
| `id`           | string               | generated| `th-` + 5 chars, see §3.4 |
| `title`        | string               | required | non-empty after trimming, ≤ 500 chars, a single line with no control characters |
| `description`  | string               | `""`     | free-form markdown |
| `status`       | enum                 | `open`   | `open` \| `in_progress` \| `closed` |
| `type`         | enum                 | `task`   | `task` \| `bug` \| `feature` \| `epic` \| `chore` |
| `priority`     | int 0–4              | `2`      | 0 = critical … 4 = backlog. Input accepts `2` or `P2` |
| `assignee`     | string \| null       | null     | trimmed; a blank `-a` value means unassigned |
| `parent`       | issue id \| null     | null     | grouping only, see §3.3 |
| `labels`       | set of strings       | `[]`     | non-empty, no whitespace, no commas |
| `blocked_by`   | set of issue ids     | `[]`     | `blocks` dependencies, see §3.2 |
| `comments`     | list of Comment      | `[]`     | append-only, oldest first |
| `created_at`   | RFC 3339 UTC         | now      | |
| `updated_at`   | RFC 3339 UTC         | now      | bumped by every mutation of the issue, its labels, deps, or comments |
| `closed_at`    | RFC 3339 UTC \| null | null     | set iff `status = closed` |
| `close_reason` | string \| null       | null     | set by `th close -r`; cleared on reopen |

**Comment**: `{ "author": string, "body": string, "created_at": RFC 3339 }`.

Timestamps are UTC with microsecond precision, formatted
`YYYY-MM-DDTHH:MM:SS.ffffffZ`.

### 3.2 Dependencies (`blocks`)

There is one dependency kind. `th dep add A B` means **A is blocked by B**
(A depends on B). Rules:

- Both issues must exist; `A ≠ B`.
- Adding a dependency that would create a cycle in the `blocked_by` graph is
  rejected (`error: dependency would create a cycle: A -> B -> … -> A`).
- Adding an existing dependency is a no-op (exit 0).
- A dependency on a **closed** issue does not block.

### 3.3 Parent

`parent` is purely organizational (epics, sub-tasks). It has **no effect on
readiness or closing**: a parent can be closed with open children, and a child
of a blocked parent can still be ready. Rules: the parent must exist, an issue
cannot be its own parent, and setting a parent that would create a cycle in the
parent chain is rejected.

### 3.4 IDs

- Format: `th-` followed by exactly **5 characters** from `[0-9a-z]`
  (36⁵ ≈ 60M possible IDs), e.g. `th-a3f9k`.
- Generated from a cryptographically random source. On collision with an
  existing ID, regenerate (up to 10 attempts, then error).
- The prefix `th-` is fixed for every store.
- **Input resolution** (every command that takes an ID): input is lowercased;
  the `th-` prefix is optional (`a3f9k` ≡ `th-a3f9k`). Only exact matches
  resolve — no partial or fuzzy matching. Unknown ID →
  `error: issue not found: th-a3f9k`.

### 3.5 Ready and blocked

- An issue is **blocked** if its status is not `closed` and at least one issue
  in its `blocked_by` set has status ≠ `closed`.
- An issue is **ready** if `status = open` **and** it is not blocked.
  (`in_progress` is never ready: it is already claimed.)

### 3.6 Sort order

All listings (`list`, `ready`, `search`) sort by `priority` ascending, then
`created_at` ascending, then `id` ascending. Most urgent and oldest come first.

### 3.7 Actor

The actor (comment author and claimer) is, in order: `$THREADS_ACTOR`,
`$USER`, then the literal `unknown`. There is no `--actor` flag; agents set
the environment variable.

## 4. CLI conventions

- Invocation: `th [--json] <command> [args]`. `--json` is a global flag and
  may appear before or after the subcommand.
- **Text output** (default) is compact and line-oriented (formats in §6).
- **JSON output** (`--json`) is defined per command in §5. Every issue is
  represented with the single **Issue object** shape (§6.2).
- **Errors** always go to **stderr** as `error: <message>` (also in `--json`
  mode). Nothing is written to stdout on failure.
- **Exit codes**: `0` success, `1` any runtime error (not found, validation,
  cycle, no store, DB error), `2` usage error (bad flags or arguments; clap's
  default).
- **Multi-ID commands** (`show`, `close`, `reopen`) validate every ID before
  changing anything; if any ID is invalid, nothing is changed and the command
  exits 1. All writes in one command happen in one transaction.
- `th --help`, `th <cmd> --help`, and `th --version` are provided by the
  argument parser.
- Text read from flags may also come from stdin where noted, via `-` as the
  value (for example `-d -`), so long markdown needs no shell quoting.

## 5. Commands

There are 15 top-level commands: `init`, `create`, `show`, `list`, `ready`,
`search`, `update`, `close`, `reopen`, `dep` (`add` / `rm`), `comment`,
`where`, `export`, `import`, `agents`.

### 5.1 `th init`

Create a store.

- Target directory: `$THREADS_DIR` if set (created with parents if missing),
  else `./.threads`.
- Creates `threads.db` (schema in §7) and `.gitignore` containing `*`.
- If `threads.db` already exists there: `error: store already exists at <path>`,
  exit 1.
- If the directory or `.gitignore` cannot be created:
  `error: cannot create store at <path>: <io message>`, exit 1.
- Text output: `Initialized threads store at <absolute dir>`.
  JSON output: `{"path": "<absolute dir>"}`.

### 5.2 `th create <TITLE>`

| Flag | Meaning |
|------|---------|
| `-d, --description <TEXT\|->` | description (`-` reads stdin) |
| `-t, --type <TYPE>` | default `task` |
| `-p, --priority <0-4\|P0-P4>` | default `2` |
| `-a, --assignee <NAME>` | |
| `-l, --label <LABEL>` | repeatable; comma-separated also accepted |
| `--parent <ID>` | |
| `--blocked-by <ID>` | repeatable; adds dependencies (same rules as `dep add`) |

- Text output: **the new ID only** (`th-a3f9k`), so `id=$(th create "…")` works.
- JSON output: the Issue object.

### 5.3 `th show <ID>...`

- Text: one detail block per issue (§6.3), separated by a blank line.
- JSON: an array of Issue objects, in argument order.

### 5.4 `th list`

Lists issues. Without `--all`, closed issues are hidden.

| Flag | Meaning |
|------|---------|
| `-s, --status <S>` | repeatable; filter to these statuses (overrides the default hiding of closed) |
| `-t, --type <T>` | repeatable |
| `-p, --priority <P>` | repeatable |
| `-a, --assignee <NAME>` | exact match |
| `-l, --label <L>` | repeatable; issue must have **all** given labels |
| `--parent <ID>` | direct children of ID |
| `--blocked` | only blocked issues (§3.5) |
| `--all` | include closed |
| `-n, --limit <N>` | at most N rows (0 = no limit, the default) |

All filters combine with AND.

- Text: one line per issue (§6.1). An empty result prints nothing and exits 0.
- JSON: an array of Issue objects (`[]` when empty).

### 5.5 `th ready`

Lists ready issues (§3.5) in the standard sort order (§3.6).

Flags: `-a/--assignee`, `-l/--label` (repeatable, AND), `-t/--type`,
`-n/--limit`.

- Text: one line per issue (§6.1). Empty → prints nothing, exit 0.
- JSON: an array of Issue objects.

### 5.6 `th search <QUERY>`

A case-insensitive substring match against title, description, and comment
bodies. Closed issues are hidden unless `--all` is given. Also accepts
`-n/--limit`. Output is the same as `list`.

### 5.7 `th update <ID>`

Changes fields on a single issue. At least one flag is required (otherwise
usage error, exit 2).

| Flag | Meaning |
|------|---------|
| `--title <TEXT>` | |
| `-d, --description <TEXT\|->` | replaces the description |
| `-s, --status <open\|in_progress>` | `closed` is rejected; use `th close` |
| `-t, --type <T>` | |
| `-p, --priority <P>` | |
| `-a, --assignee <NAME>` | `""` clears |
| `--parent <ID>` | `""` clears |
| `--add-label <L>` | repeatable |
| `--remove-label <L>` | repeatable; removing an absent label is a no-op |
| `--claim` | atomically sets `assignee = actor` and `status = in_progress` (see below) |

`--claim` fails with exit 1 if the issue is closed, or is assigned to someone
other than the actor (`error: th-a3f9k is claimed by alice`). It succeeds as a
no-op if the actor already holds the claim. It cannot be combined with `-s` or
`-a`.

Setting `-s open` on a closed issue is rejected; use `th reopen`.

- Text: `Updated th-a3f9k`. JSON: the Issue object.

### 5.8 `th close <ID>... [-r, --reason <TEXT>]`

Sets `status = closed`, `closed_at = now`, and `close_reason` (if given).
Closing an issue that is already closed is an error. Closing is allowed even
when the issue is blocked or has open children.

- Text: `Closed th-a3f9k` (one line per ID). JSON: an array of Issue objects.

### 5.9 `th reopen <ID>...`

Sets `status = open` and clears `closed_at` and `close_reason`. Reopening an
issue that is not closed is an error.

- Text: `Reopened th-a3f9k` (one line per ID). JSON: an array of Issue objects.

### 5.10 `th dep add <ID> <BLOCKER>`

Makes ID blocked by BLOCKER, following the rules in §3.2.
Text: `th-a3f9k blocked by th-x8k2m`. JSON: the Issue object for ID.

### 5.11 `th dep rm <ID> <BLOCKER>`

Removes the dependency. Removing a dependency that does not exist is a no-op
(exit 0). Text: `th-a3f9k no longer blocked by th-x8k2m`. JSON: the Issue
object for ID.

### 5.12 `th comment <ID> [TEXT]`

Appends a comment whose author is the actor. If TEXT is omitted or is `-`,
the body is read from stdin. An empty body (after trimming) is an error.

- Text: `Commented on th-a3f9k`. JSON: the Issue object.

### 5.13 `th where`

Prints the absolute path of the resolved store directory (one line), so it can
be used as `ls "$(th where)"`. JSON: `{"path": "..."}`.

### 5.14 `th export`

Writes every issue, closed ones included, to **stdout** as JSONL: one Issue
object (§6.2) per line, sorted by `id`, newline-terminated. `--json` makes no
difference here.

```sh
th export > threads-backup.jsonl
th export | jq -c 'select(.status != "closed")'
```

### 5.15 `th import`

Reads JSONL Issue objects from **stdin** and upserts them by `id`:

- New IDs are inserted. Existing IDs have all fields **replaced** with the
  imported values, including `labels`, `blocked_by`, and `comments`.
- Issues that are not in the input are left untouched.
- Each line must be a complete, valid Issue object (§6.2), and all fields are
  validated as for normal commands. `id` must match the ID format. Blank lines
  are ignored.
- After all lines are applied, every `parent` and `blocked_by` reference must
  resolve to an existing issue and the graphs must be acyclic.
- The import is **all-or-nothing**: any error rolls back the whole import and
  reports the first offending line, e.g.
  `error: line 12: unknown status "blocked"`.
- Text: `Imported N issues (A added, U updated)`, or `Imported 1 issue (…)`
  when N is 1.
  JSON: `{"added": A, "updated": U}`.

`th export | th import` is an identity operation, and `th import` on a fresh
store restores a backup.

### 5.16 `th agents`

Prints the agent-instructions snippet (§8) to stdout. It never reads or writes
any file, and it does not require a store.

```sh
th agents >> AGENTS.md     # install
```

To update the snippet, delete the block between its marker comments and append
it again; for example:

```sh
sed -i '' '/<!-- th:begin -->/,/<!-- th:end -->/d' AGENTS.md && th agents >> AGENTS.md
```

## 6. Output formats

### 6.1 Issue line (`list`, `ready`, `search`)

```
{id}  P{priority}  {status:<11}  {type:<7}  {title}
```

Fields are separated by two spaces, and `status` and `type` are padded on the right to a
fixed width. Example:

```
th-a3f9k  P1  open         bug      Login fails with SSO
th-x8k2m  P2  in_progress  feature  Add CSV export
```

There is no color, no icons, and no header or footer line.

### 6.2 Issue object (JSON)

The same shape is used by every `--json` output and by `export` / `import`. Key
order is fixed as shown. Optional fields are always present, as `null`.

```json
{
  "id": "th-a3f9k",
  "title": "Login fails with SSO",
  "description": "",
  "status": "open",
  "type": "bug",
  "priority": 1,
  "assignee": null,
  "parent": "th-q0e4d",
  "labels": ["auth"],
  "blocked_by": ["th-x8k2m"],
  "created_at": "2026-12-08T17:14:58.641076Z",
  "updated_at": "2026-12-08T17:14:58.694801Z",
  "closed_at": null,
  "close_reason": null,
  "comments": [
    {"author": "connor", "body": "Repro on staging", "created_at": "2026-12-08T17:20:01.000000Z"}
  ]
}
```

`labels` and `blocked_by` are sorted ascending.

### 6.3 Detail block (`show`)

```
th-a3f9k  Login fails with SSO
status: open   type: bug   priority: P1   assignee: -
parent: th-q0e4d
labels: auth
blocked by: th-x8k2m (open) Add CSV export
blocks: th-m21zz (open) Ship release
children: th-9vv0a (closed) Write repro
created: 2026-12-08T17:14:58Z   updated: 2026-12-08T17:14:58Z
closed: 2026-12-09T10:00:00Z (fixed upstream)

<description, verbatim>

-- connor, 2026-12-08T17:20:01Z
Repro on staging
```

A line whose value would be empty is omitted (`parent`, `labels`,
`blocked by`, `blocks`, `children`, `closed`). Note that `blocks` (the reverse
dependencies) and `children` appear only here and are not stored fields. The
description block is omitted if the description is empty.

## 7. Database schema

```sql
PRAGMA user_version = 1;

CREATE TABLE issues (
  id           TEXT PRIMARY KEY,
  title        TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 500),
  description  TEXT NOT NULL DEFAULT '',
  status       TEXT NOT NULL DEFAULT 'open'
               CHECK (status IN ('open','in_progress','closed')),
  type         TEXT NOT NULL DEFAULT 'task'
               CHECK (type IN ('task','bug','feature','epic','chore')),
  priority     INTEGER NOT NULL DEFAULT 2 CHECK (priority BETWEEN 0 AND 4),
  assignee     TEXT,
  parent       TEXT REFERENCES issues(id),
  created_at   TEXT NOT NULL,
  updated_at   TEXT NOT NULL,
  closed_at    TEXT,
  close_reason TEXT,
  CHECK ((status = 'closed') = (closed_at IS NOT NULL))
);

CREATE TABLE labels (
  issue_id TEXT NOT NULL REFERENCES issues(id) ON DELETE CASCADE,
  label    TEXT NOT NULL,
  PRIMARY KEY (issue_id, label)
);

CREATE TABLE deps (
  issue_id   TEXT NOT NULL REFERENCES issues(id) ON DELETE CASCADE,  -- blocked
  blocker_id TEXT NOT NULL REFERENCES issues(id),                    -- blocker
  PRIMARY KEY (issue_id, blocker_id),
  CHECK (issue_id <> blocker_id)
);

CREATE TABLE comments (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  issue_id   TEXT NOT NULL REFERENCES issues(id) ON DELETE CASCADE,
  author     TEXT NOT NULL,
  body       TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE INDEX idx_issues_status ON issues(status, priority, created_at);
CREATE INDEX idx_deps_blocker  ON deps(blocker_id);
CREATE INDEX idx_comments_issue ON comments(issue_id);
```

Connection settings: `PRAGMA foreign_keys = ON`, `journal_mode = WAL`,
`busy_timeout = 5000`. Every command runs in a single transaction; write
commands use `BEGIN IMMEDIATE`, so concurrent agents serialize rather than
interleave.

If `user_version` is greater than the version the binary understands, `th`
exits with `error: store schema vN is newer than this th (v1)`. Future schema
changes migrate forward by bumping `user_version`.

## 8. Agent instructions snippet (`th agents` output)

This is the exact output, including the marker comments:

````markdown
<!-- th:begin -->
## Issue tracking with Threads (`th`)

This project tracks work with `th`, a local issue tracker. Use it instead of
TODO lists or markdown plans. Add `--json` to any command for machine-readable
output.

```bash
th ready                         # open, unblocked work, most urgent first
th show <id>                     # details, blockers, comments
th update <id> --claim           # assign to yourself + mark in_progress
th close <id> -r "what was done" # finish
th create "title" -t bug -p 1 -d "details"   # prints the new id
th dep add <id> <blocker-id>     # <id> can't start until <blocker-id> closes
th comment <id> "note"           # leave context for the next session
th list / th search "text"       # browse (add --all to include closed)
```

Workflow: `th ready` → `th update <id> --claim` → do the work → `th close <id> -r "..."`.
File follow-ups you discover with `th create` (link with `th dep add`) instead
of widening the current change. Priorities: 0 critical … 4 backlog.
Set `THREADS_ACTOR` to your agent name so claims and comments are attributed.
<!-- th:end -->
````

## 9. Composition recipes (non-normative)

```sh
th agents >> AGENTS.md                              # install agent docs
next=$(th ready --json | jq -r '.[0].id // empty')  # pick next task
th list -l stale --json | jq -r '.[].id' | xargs th close -r "stale"
th export > ~/backups/threads-$(date +%F).jsonl     # backup
ssh box 'th export' | th import                     # pull issues from elsewhere
th export | jq -c '.priority = 4' | th import       # bulk edit
```

## 10. Explicitly out of scope

The following `br` features are cut. Each is either unnecessary for the core
loop or achievable by composition:

| `br` feature | Threads answer |
|---|---|
| JSONL auto-export, dirty tracking, auto-import, `sync`, 3-way merge | SQLite only; explicit `export` / `import` |
| `agents --add/--update/--remove/--check`, AGENTS.md editing | `th agents >> AGENTS.md` |
| `robot-docs`, `capabilities`, `schema`, `info` | `th agents`, `--help`, this spec |
| `.beads/` config.yaml, metadata.json, user config, `config` cmd, `BD_*` env | none; the only env vars are `THREADS_DIR` and `THREADS_ACTOR` |
| `--db`, redirect files, worktree detection, cross-project routes | `THREADS_DIR` plus a shim (§2.3) |
| Adaptive-length hash IDs, partial-ID matching, dotted child IDs, configurable prefix | fixed `th-` + 5 chars, exact match |
| Statuses blocked/deferred/draft/pinned/tombstone, `defer`/`undefer` | 3 statuses; use labels (e.g. `-l later`) |
| 11 dependency types, parent-blocked propagation, epic rollup | `blocks` only; `parent` is grouping only |
| design / acceptance / notes / owner / due / estimate / external_ref fields | put it in the description or comments |
| `delete`, tombstones | `th close -r "wontfix"` / `"duplicate"` |
| `q`, `blocked`, `label`, `count`, `stats`, `epic`, `dep tree/list/cycles`, `stale`, `graph` | `create`, `list --blocked`, `update --add-label`, `list --json \| jq length`, `show` |
| events/audit trail, `audit`, `history`, `changelog`, `orphans`, `lint`, `query` | out of scope |
| `gate`, `capacity`, `coordination`, `scheduler`, close policies | out of scope |
| `doctor`, `upgrade`, `completions`, `vcs-status`, MCP server, TOON/CSV output | out of scope |
| Colored/iconified output, `--quiet`, `-v` | plain text only |
| Structured JSON error envelopes, 8 exit codes | `error:` on stderr; exit 0/1/2 |

## 11. Implementation notes (non-normative)

- Suggested crates: `clap` (derive), `rusqlite` with the `bundled` feature,
  `serde` / `serde_json`, `getrandom` (or `rand`) for IDs, and `time` or
  `chrono` for RFC 3339. No async runtime.
- Suggested layout: `main.rs` (CLI), `store.rs` (discovery, schema, queries),
  `model.rs` (Issue, enums, validation), `repr.rs` (text and JSON).
  The target is about 1.5–2.5k lines.
- Acceptance test: drive each command through a temporary `THREADS_DIR` and
  assert on stdout, stderr, and exit code. Include an `export | import`
  round-trip test.
