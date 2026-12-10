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
