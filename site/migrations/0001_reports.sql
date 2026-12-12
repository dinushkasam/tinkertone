-- Feedback and crash reports from POST /api/report. issue is the GitHub issue the report
-- opened; a report without one wasn't delivered.
CREATE TABLE reports (
  id INTEGER PRIMARY KEY,
  received TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  kind TEXT NOT NULL CHECK (kind IN ('feedback', 'crash')),
  version TEXT NOT NULL,
  os TEXT NOT NULL,
  message TEXT NOT NULL,
  email TEXT,
  backtrace TEXT,
  issue INTEGER
);

-- When each address last sent reports, for the limit per address; rows go after an hour.
CREATE TABLE report_senders (
  ip TEXT NOT NULL,
  at INTEGER NOT NULL
);
-- The count per address reads (ip, at); the cleanup of old rows, on every report, reads at.
CREATE INDEX report_senders_ip_at ON report_senders (ip, at);
CREATE INDEX report_senders_at ON report_senders (at);
