//! Narrow replay upgrades for historical Codex transcript metadata.

use super::*;

pub(super) fn receipt_key(
    forwarder_identity: &str,
    source_record_id: &str,
    shared_bearer: bool,
) -> String {
    if shared_bearer {
        source_record_id.to_owned()
    } else {
        format!(
            "principal:sha256:{}",
            hex::encode(Sha256::digest(
                format!("{forwarder_identity}\0{source_record_id}").as_bytes()
            ))
        )
    }
}

// The revision identifies the line (or Gemini record position and content).
// A replacement changes the epoch and the agent's derived record ID.
pub(super) fn retained_log(
    tx: &rusqlite::Transaction<'_>,
    envelope: &EvidenceEnvelope,
    entry: &LogBatchEntry,
    namespace: &str,
    shared_bearer: bool,
) -> anyhow::Result<Option<(i64, bool)>> {
    let Some(timestamp) = &envelope.timestamp else {
        return Ok(None);
    };
    let mut stmt = tx.prepare_cached(
        "SELECT l.id, l.metadata_json, r.source_record_id, r.source_epoch, r.request_fingerprint, r.envelope_record_id
         FROM logs l LEFT JOIN ai_transcript_forward_receipts r ON r.log_id = l.id
         WHERE l.timestamp = ?1 AND l.ai_tool = ?2 AND l.hostname = ?3
           AND l.ai_session_id IS ?4 AND l.ai_transcript_path = ?5
           AND l.message = ?6 AND l.ai_project IS ?7 AND json_valid(l.metadata_json)
           AND json_extract(l.metadata_json, '$.source.source_identity') = ?8
           AND json_extract(l.metadata_json, '$.source.source_revision') = ?9",
    )?;
    let source = &envelope.source;
    let mut rows = stmt.query(rusqlite::params![
        timestamp,
        source.provider,
        entry.hostname,
        entry.ai_session_id,
        source.locator,
        entry.message,
        entry.ai_project,
        source.source_identity,
        source.source_revision,
    ])?;
    while let Some(row) = rows.next()? {
        let mut metadata: serde_json::Value = serde_json::from_str(&row.get::<_, String>(1)?)?;
        let Some(id) = metadata["source_record_id"].as_str() else {
            continue;
        };
        if let Some(key) = row.get::<_, Option<String>>(2)? {
            let mut original = envelope.clone();
            original.source.source_epoch = row.get(3)?;
            if original.source.source_epoch == source.source_epoch {
                continue;
            }
            // A named replacement has its own envelope ID behind the namespaced
            // key. The log still carries the ID of the first generation.
            let replacement: Option<String> = row.get(5)?;
            let id = replacement.as_deref().unwrap_or(id);
            original.source_record_id = if shared_bearer {
                key
            } else if receipt_key(namespace, id, false) == key {
                id.to_owned()
            } else {
                continue;
            };
            if row.get::<_, Option<String>>(4)? == Some(envelope_fingerprint(&original)?) {
                return Ok(Some((row.get(0)?, true)));
            }
        } else if shared_bearer {
            // After receipt expiry only canonical metadata remains. Require
            // full shared provenance and preserve distinct IDs in one epoch.
            let Some(epoch) = metadata["source"]["source_epoch"].as_str() else {
                continue;
            };
            if epoch == source.source_epoch && id != envelope.source_record_id {
                continue;
            }
            metadata["source_record_id"] = serde_json::json!(envelope.source_record_id);
            metadata["source"]["source_epoch"] = serde_json::json!(source.source_epoch);
            // Supplemental titles can change independently of the source line,
            // just as in envelope_fingerprint.
            metadata["source"]["title"] = serde_json::json!(source.title);
            metadata["source"]["title_provenance"] = serde_json::json!(source.title_provenance);
            if Some(metadata)
                == entry
                    .metadata_json
                    .as_deref()
                    .map(serde_json::from_str)
                    .transpose()?
            {
                return Ok(Some((row.get(0)?, false)));
            }
        }
    }
    Ok(None)
}

fn prior_fingerprint_matches(
    tx: &rusqlite::Transaction<'_>,
    envelope: &EvidenceEnvelope,
    previous: Option<&str>,
    stored_locator: Option<&str>,
    receipt_key: &str,
) -> anyhow::Result<bool> {
    match previous {
        Some(hash) if hash.starts_with("evidence-v2:sha256:") => {
            v2_fingerprint_matches(envelope, stored_locator, hash)
        }
        Some(hash) if hash.starts_with("evidence-v3:sha256:") => {
            transient_v3_fingerprint_matches(envelope, hash)
        }
        Some(hash) if hash.starts_with("sha256:") => {
            old_fingerprint_matches(tx, receipt_key, envelope, hash)
        }
        None => legacy_receipt_matches(tx, receipt_key, envelope),
        _ => Ok(false),
    }
}

fn replay_fingerprint(
    envelope: &EvidenceEnvelope,
    stored_locator: Option<&str>,
    context: &ForwardedEventContext,
) -> anyhow::Result<String> {
    // Match the project deliberately preserved in the canonical log, so a
    // restored worktree or equivalent reparse can replay its accepted history.
    let mut canonical = envelope.clone();
    canonical.ai_project = context.ai_project.clone();
    canonical_v2_fingerprint(&canonical, stored_locator)?.ok_or_else(|| IdempotencyConflict.into())
}

pub(super) fn accept_codex_project_reclassification(
    tx: &rusqlite::Transaction<'_>,
    envelope: &EvidenceEnvelope,
    previous: Option<&str>,
    stored_locator: Option<&str>,
    receipt_key: &str,
    context: &ForwardedEventContext,
) -> anyhow::Result<bool> {
    if envelope.source.provider != "codex" {
        return Ok(false);
    }
    let Some(incoming_project) = envelope.ai_project.as_deref() else {
        return Ok(false);
    };
    let stored_project: Option<String> = tx.query_row(
        "SELECT ai_project FROM logs WHERE id = ?1",
        [context.log_id],
        |row| row.get(0),
    )?;
    let Some(stored_project) = stored_project else {
        return Ok(false);
    };
    if stored_project == incoming_project {
        return Ok(false);
    }

    // A deleted Codex app worktree can no longer supply its .git pointer.
    // Re-scanning the same source line then hashes the raw worktree path
    // instead of the durable project root. Require the previous receipt to
    // prove every other evidence field before accepting this metadata drift.
    let mut original = envelope.clone();
    original.ai_project = Some(stored_project);
    let mut matched = false;
    for clear_events in [false, true] {
        if clear_events {
            original.mcp_events.clear();
            original.hook_events.clear();
        }
        matched = prior_fingerprint_matches(tx, &original, previous, stored_locator, receipt_key)?;
        if matched {
            break;
        }
    }
    if !matched {
        return Ok(false);
    }

    insert_forwarded_events_in_tx(tx, envelope, context)?;
    let fingerprint = replay_fingerprint(envelope, stored_locator, context)?;
    tx.execute(
        "UPDATE ai_transcript_forward_receipts
         SET request_fingerprint = ?2 WHERE source_record_id = ?1",
        rusqlite::params![receipt_key, fingerprint],
    )?;
    // Keep the original canonical project; it was resolved while the
    // worktree existed and is more useful than the now-deleted local path.
    Ok(true)
}

pub(super) fn accept_codex_whitespace_reparse(
    tx: &rusqlite::Transaction<'_>,
    envelope: &EvidenceEnvelope,
    previous: Option<&str>,
    stored_locator: Option<&str>,
    receipt_key: &str,
    context: &ForwardedEventContext,
) -> anyhow::Result<bool> {
    if envelope.source.provider != "codex" {
        return Ok(false);
    }
    let (stored_message, stored_project, metadata_json): (String, Option<String>, Option<String>) =
        tx.query_row(
            "SELECT message, ai_project, metadata_json FROM logs WHERE id = ?1",
            [context.log_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
    if !stored_message
        .split_whitespace()
        .eq(envelope.message.split_whitespace())
    {
        return Ok(false);
    }
    let Some(stored_project) = stored_project else {
        return Ok(false);
    };
    if envelope.ai_project.is_none() {
        return Ok(false);
    }
    let Some(metadata_json) = metadata_json else {
        return Ok(false);
    };
    let metadata: serde_json::Value = serde_json::from_str(&metadata_json)?;
    let stored_kind = metadata
        .get("event_kind")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("unknown");
    let incoming_kind = envelope.event_kind.as_deref().unwrap_or("unknown");
    if stored_kind != incoming_kind
        && !(stored_kind == "unknown" && matches!(incoming_kind, "user" | "assistant"))
    {
        return Ok(false);
    }

    // The same Codex source revision may have a historical message format
    // and an unknown speaker. A deleted app worktree may also
    // change its derived project hash. Reconstruct the old envelope and
    // require its exact receipt fingerprint before changing any canonical row.
    let mut original = envelope.clone();
    original.message = stored_message;
    original.ai_project = Some(stored_project);
    original.event_kind = Some(stored_kind.to_string());
    let mut matched = false;
    for clear_events in [false, true] {
        if clear_events {
            original.mcp_events.clear();
            original.hook_events.clear();
        }
        matched = prior_fingerprint_matches(tx, &original, previous, stored_locator, receipt_key)?;
        if matched {
            break;
        }
    }
    if !matched {
        return Ok(false);
    }

    insert_forwarded_events_in_tx(tx, envelope, context)?;
    let fingerprint = replay_fingerprint(envelope, stored_locator, context)?;
    tx.execute(
        "UPDATE ai_transcript_forward_receipts
         SET request_fingerprint = ?2 WHERE source_record_id = ?1",
        rusqlite::params![receipt_key, fingerprint],
    )?;
    tx.execute(
        "UPDATE logs SET message = ?2,
                         metadata_json = json_set(metadata_json, '$.event_kind', ?3)
         WHERE id = ?1",
        rusqlite::params![context.log_id, envelope.message, incoming_kind],
    )?;
    Ok(true)
}

pub(super) fn upgrade_codex_message_role(
    tx: &rusqlite::Transaction<'_>,
    envelope: &EvidenceEnvelope,
    previous: Option<&str>,
    stored_locator: Option<&str>,
    receipt_key: &str,
    context: &ForwardedEventContext,
) -> anyhow::Result<bool> {
    let Some(kind @ ("user" | "assistant")) = envelope.event_kind.as_deref() else {
        return Ok(false);
    };
    if envelope.source.provider != "codex" {
        return Ok(false);
    }

    let mut old = envelope.clone();
    old.event_kind = Some("unknown".to_string());
    let mut matched = false;
    for clear_events in [false, true] {
        if clear_events {
            old.mcp_events.clear();
            old.hook_events.clear();
        }
        matched = prior_fingerprint_matches(tx, &old, previous, stored_locator, receipt_key)?;
        if matched {
            break;
        }
    }
    if !matched {
        return Ok(false);
    }

    // The old fingerprint proves that every other evidence field is equal.
    // Preserve the canonical log and add only the corrected speaker label and
    // any newly available structured events in the same transaction.
    insert_forwarded_events_in_tx(tx, envelope, context)?;
    let fingerprint = replay_fingerprint(envelope, stored_locator, context)?;
    tx.execute(
        "UPDATE ai_transcript_forward_receipts
         SET request_fingerprint = ?2 WHERE source_record_id = ?1",
        rusqlite::params![receipt_key, fingerprint],
    )?;
    tx.execute(
        "UPDATE logs SET metadata_json = json_set(metadata_json, '$.event_kind', ?2)
         WHERE id = ?1",
        rusqlite::params![context.log_id, kind],
    )?;
    Ok(true)
}
