//! Refresh of the `ai_session_rollup` materialization.
//!
//! `queries.rs` reads the rollup; the runtime's maintenance task calls
//! [`refresh_ai_session_rollup_if_stale`] on a fixed cadence.

use anyhow::Result;
use rusqlite::params;

use super::pool::{DbPool, migration_applied, table_exists};

/// Migration 66: track which AI sessions lost rows.
pub(super) fn apply_migration_66(conn: &mut rusqlite::Connection) -> Result<()> {
    if migration_applied(conn, 66)? {
        return Ok(());
    }
    let tx = conn.transaction()?;
    // Sparse historical schemas can lack the rollup.
    if table_exists(&tx, "ai_session_rollup_meta")? {
        tx.execute_batch(include_str!("session_rollup_66.sql"))?;
    }
    tx.execute("INSERT INTO schema_migrations(version) VALUES(66)", [])?;
    tx.commit()?;
    Ok(())
}

/// Whether AI rows were appended after the last refresh's `source_max_id`. `id`
/// is a monotonic AUTOINCREMENT PK, so this rowid range sees every append.
/// Deletions are recorded per session in `ai_session_rollup_dirty` by the
/// `logs_ai_session_dirty` trigger, in the same transaction as the delete.
pub(super) const HAS_NEW_AI_ROWS: &str = "SELECT EXISTS(SELECT 1 FROM logs NOT INDEXED
    WHERE id > ?1 AND ai_project IS NOT NULL AND ai_project != '')";

/// Plain rows a skipped refresh may leave behind the watermark before moving it.
/// Without this, every tick of a host with no AI traffic rescans a longer range.
pub(super) const MAX_IDLE_ROWS: i64 = 10_000;

/// Sessions recomputed per pass after deletions. Bounds both the read snapshot
/// (a long one stops the WAL from being recycled) and the write transaction.
pub(super) const DIRTY_SESSIONS_PER_PASS: i64 = 200;

/// Outcome of a conditional rollup refresh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RollupRefresh {
    /// The source fingerprint changed; the rollup was recomputed.
    Refreshed { row_count: usize },
    /// The source fingerprint was unchanged since the last refresh; the
    /// expensive re-aggregation was skipped.
    Skipped,
}

/// Bring the rollup up to date with appended and deleted AI rows.
///
/// Appended rows are merged into their session's stored summary. A session that
/// lost rows is recomputed from its surviving rows, or removed when none are
/// left. Every session is only aggregated when `needs_rebuild` is set:
/// before the first refresh, and once after migration 66.
pub fn refresh_ai_session_rollup_if_stale(pool: &DbPool) -> Result<RollupRefresh> {
    let mut outcome = RollupRefresh::Skipped;
    // Each pass is its own short snapshot and write transaction.
    while let RollupRefresh::Refreshed { row_count } = refresh_sessions(pool, false)? {
        outcome = RollupRefresh::Refreshed { row_count };
    }
    Ok(outcome)
}

#[cfg(test)]
pub(super) fn refresh_ai_session_rollup(pool: &DbPool) -> Result<usize> {
    match refresh_sessions(pool, true)? {
        RollupRefresh::Refreshed { row_count } => Ok(row_count),
        RollupRefresh::Skipped => unreachable!("forced refresh"),
    }
}

fn refresh_sessions(pool: &DbPool, force: bool) -> Result<RollupRefresh> {
    // ONE connection for BOTH phases — the TEMP tables are connection-local.
    // Only the swap needs a write transaction.
    let mut conn = pool.get()?;

    // --- Phase 1: BUILD under a read snapshot (no write lock held) ---------
    // A DEFERRED transaction takes a WAL read snapshot on its first read and
    // never upgrades to a writer here (we only CREATE TEMP + SELECT), so it
    // does not contend for the single WAL writer slot. The watermark, the dirty
    // set and the aggregation all read from this one consistent snapshot.
    let (newest, rebuild) = {
        let build = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Deferred)?;
        let (needs_rebuild, last): (bool, i64) = build.query_row(
            "SELECT needs_rebuild, source_max_id FROM ai_session_rollup_meta WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let rebuild = force || needs_rebuild;
        let newest: i64 =
            build.query_row("SELECT COALESCE(MAX(id), 0) FROM logs", [], |r| r.get(0))?;
        build.execute_batch(
            "DROP TABLE IF EXISTS _ai_rollup_staging;
             DROP TABLE IF EXISTS _ai_rollup_dirty;",
        )?;
        // A rebuild covers every session, so it settles every mark at once.
        build.execute(
            "CREATE TEMP TABLE _ai_rollup_dirty AS
             SELECT ai_project, ai_tool, ai_session_id, hostname, deletions
               FROM main.ai_session_rollup_dirty LIMIT ?1",
            [if rebuild { -1 } else { DIRTY_SESSIONS_PER_PASS }],
        )?;
        let dirty: bool =
            build.query_row("SELECT EXISTS(SELECT 1 FROM _ai_rollup_dirty)", [], |r| {
                r.get(0)
            })?;
        if !rebuild && !dirty && !build.query_row(HAS_NEW_AI_ROWS, [last], |r| r.get(0))? {
            build.commit()?;
            if newest - last > MAX_IDLE_ROWS {
                conn.execute(
                    "UPDATE ai_session_rollup_meta SET source_max_id = ?1 WHERE id = 1",
                    [newest],
                )?;
            }
            return Ok(RollupRefresh::Skipped);
        }
        let columns = "l.id, l.ai_project, l.ai_tool, l.ai_session_id, l.hostname,
                       l.ai_transcript_path, l.timestamp, l.metadata_json";
        let eligible = "l.ai_project IS NOT NULL AND l.ai_project != ''
                    AND l.ai_tool IS NOT NULL AND l.ai_tool != ''
                    AND l.ai_session_id IS NOT NULL AND l.ai_session_id != ''";
        let source = if rebuild {
            format!("SELECT {columns} FROM logs l WHERE {eligible}")
        } else {
            // Force a rowid range scan for appends, even on very long sessions.
            // Dirty sessions read all their rows, so leave them out of the merge.
            format!(
                "SELECT {columns} FROM logs l NOT INDEXED
                  WHERE l.id > {last} AND {eligible}
                    AND NOT EXISTS (SELECT 1 FROM _ai_rollup_dirty d
                      WHERE (d.ai_project,d.ai_tool,d.ai_session_id,d.hostname) =
                            (l.ai_project,l.ai_tool,l.ai_session_id,l.hostname))
                 UNION ALL
                 SELECT {columns} FROM _ai_rollup_dirty d
                  CROSS JOIN logs l INDEXED BY idx_logs_stream_session_id
                  WHERE l.ai_project = d.ai_project AND l.ai_tool = d.ai_tool
                    AND l.ai_session_id = d.ai_session_id AND l.hostname = d.hostname"
            )
        };
        // TEMP table: connection-local, spills to the temp store (/tmp), never
        // to /data. Fetch the latest newly titled row by id once per session so
        // its title and provenance always stay together.
        build.execute(
            &format!(
                "CREATE TEMP TABLE _ai_rollup_staging AS
             WITH sessions AS (
               SELECT ai_project, ai_tool, ai_session_id, hostname,
                      MIN(ai_transcript_path) AS ai_transcript_path,
                      MIN(timestamp) AS first_seen, MAX(timestamp) AS last_seen,
                      COUNT(*) AS event_count,
                      MAX(id) FILTER (WHERE COALESCE(
                        json_extract(metadata_json, '$.session.title'),
                        json_extract(metadata_json, '$.source.title')
                      ) IS NOT NULL) AS title_id
                 FROM ({source})
                GROUP BY ai_project, ai_tool, ai_session_id, hostname
             )
             SELECT s.ai_project, s.ai_tool, s.ai_session_id, s.hostname,
                    COALESCE(MIN(s.ai_transcript_path, p.ai_transcript_path),
                             s.ai_transcript_path, p.ai_transcript_path) AS ai_transcript_path,
                    COALESCE(MIN(s.first_seen, p.first_seen), s.first_seen) AS first_seen,
                    COALESCE(MAX(s.last_seen, p.last_seen), s.last_seen) AS last_seen,
                    s.event_count + COALESCE(p.event_count, 0) AS event_count,
                    CASE WHEN s.title_id IS NULL THEN p.title ELSE COALESCE(
                        json_extract(l.metadata_json, '$.session.title'),
                        json_extract(l.metadata_json, '$.source.title')) END AS title,
                    CASE WHEN s.title_id IS NULL THEN p.title_provenance ELSE COALESCE(
                        json_extract(l.metadata_json, '$.session.title_provenance'),
                        json_extract(l.metadata_json, '$.source.title_provenance')) END AS title_provenance
               FROM sessions s LEFT JOIN logs l ON l.id = s.title_id
               LEFT JOIN ai_session_rollup p ON NOT {rebuild}
                AND (p.ai_project,p.ai_tool,p.ai_session_id,p.hostname) =
                    (s.ai_project,s.ai_tool,s.ai_session_id,s.hostname)
                AND NOT EXISTS (SELECT 1 FROM _ai_rollup_dirty d
                  WHERE (d.ai_project,d.ai_tool,d.ai_session_id,d.hostname) =
                        (s.ai_project,s.ai_tool,s.ai_session_id,s.hostname))"
            ),
            [],
        )?;
        let staged: i64 =
            build.query_row("SELECT COUNT(*) FROM _ai_rollup_staging", [], |r| r.get(0))?;
        // Guard an empty swap against the full predicate in this snapshot.
        // Project-only rows advance the watermark but produce no sessions. A
        // fresh snapshot could see a concurrent insert.
        if rebuild && staged == 0 {
            let eligible: i64 = build.query_row(
                &format!("SELECT COUNT(*) FROM logs l WHERE {eligible}"),
                [],
                |r| r.get(0),
            )?;
            anyhow::ensure!(
                eligible == 0,
                "ai_session_rollup staging table is empty despite {eligible} \
                 rollup-eligible AI rows present — the build and swap MUST share one \
                 Connection (TEMP tables are connection-local); refusing to wipe the rollup"
            );
        }
        build.commit()?;
        (newest, rebuild)
    };

    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute(
        if rebuild {
            "DELETE FROM ai_session_rollup"
        } else {
            "DELETE FROM ai_session_rollup
              WHERE (ai_project, ai_tool, ai_session_id, hostname) IN
                    (SELECT ai_project, ai_tool, ai_session_id, hostname FROM _ai_rollup_dirty)"
        },
        [],
    )?;
    tx.execute(
        "INSERT OR REPLACE INTO ai_session_rollup
             (ai_project, ai_tool, ai_session_id, hostname, ai_transcript_path,
              first_seen, last_seen, event_count, title, title_provenance)
         SELECT ai_project, ai_tool, ai_session_id, hostname, ai_transcript_path,
                first_seen, last_seen, event_count, title, title_provenance
         FROM _ai_rollup_staging",
        [],
    )?;
    // Rows deleted after the snapshot raised the count: keep those marks.
    tx.execute(
        "DELETE FROM main.ai_session_rollup_dirty
          WHERE (ai_project, ai_tool, ai_session_id, hostname, deletions) IN
                (SELECT ai_project, ai_tool, ai_session_id, hostname, deletions
                   FROM _ai_rollup_dirty)",
        [],
    )?;
    let row_count: i64 =
        tx.query_row("SELECT COUNT(*) FROM ai_session_rollup", [], |r| r.get(0))?;
    tx.execute(
        "UPDATE ai_session_rollup_meta
            SET refreshed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                row_count = ?1,
                source_max_id = ?2,
                needs_rebuild = 0
          WHERE id = 1",
        params![row_count, newest],
    )?;
    tx.commit()?;
    // Drop the TEMP tables so a long-lived pooled connection doesn't carry them
    // back into the pool. Best-effort: a failure here doesn't affect the
    // already-committed swap.
    let _ = conn.execute_batch(
        "DROP TABLE IF EXISTS _ai_rollup_staging;
         DROP TABLE IF EXISTS _ai_rollup_dirty;",
    );
    Ok(RollupRefresh::Refreshed {
        row_count: row_count as usize,
    })
}
