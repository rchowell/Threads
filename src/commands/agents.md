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
