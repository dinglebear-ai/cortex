-- Remember which AI sessions lost rows, so the rollup refresh recomputes those
-- instead of every session. The trigger only leaves a mark; MIN/MAX are still
-- recomputed by the refresh, outside the deleting transaction (see migration 21).
CREATE TABLE ai_session_rollup_dirty (
    ai_project    TEXT NOT NULL,
    ai_tool       TEXT NOT NULL,
    ai_session_id TEXT NOT NULL,
    hostname      TEXT NOT NULL,
    deletions     INTEGER NOT NULL,
    PRIMARY KEY (ai_project, ai_tool, ai_session_id, hostname)
) WITHOUT ROWID;
CREATE TRIGGER logs_ai_session_dirty AFTER DELETE ON logs
WHEN old.ai_project != '' AND old.ai_tool != '' AND old.ai_session_id != '' BEGIN
    INSERT INTO ai_session_rollup_dirty
        VALUES (old.ai_project, old.ai_tool, old.ai_session_id, old.hostname, 1)
    ON CONFLICT DO UPDATE SET deletions = deletions + 1;
END;
-- Deletions made before the trigger existed are unknown: ask for one full rebuild.
ALTER TABLE ai_session_rollup_meta ADD COLUMN needs_rebuild INTEGER NOT NULL DEFAULT 1;
