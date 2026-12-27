//! Forwards local AI transcript changes (Claude/Codex/Gemini/Antigravity) to the central
//! cortex server via `POST /v1/ai-transcripts`, mirroring the local-only
//! `cortex sessions watch` path but over the network — one more supervised
//! stream inside `cortex agent`, alongside docker/journald/file-tail.
//!
//! Claude, Codex, and Antigravity projections are append-only JSONL — tailed
//! with seekable line/byte checkpoints. Gemini sessions are a single whole-file JSON object
//! (new messages appended, not a growing log file), so they're handled
//! separately in `scan_and_forward`: re-parsed in full each cycle via
//! `scanner::gemini::parse_file`, with the checkpoint tracking a *record
//! index* instead of a byte offset.
//!
//! File notifications target active sessions. Periodic discovery still
//! advances through historical sessions and repairs missed notifications.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ai_project::normalize_local_ai_project_path;
use crate::ai_transcript_ingest::{
    AI_TRANSCRIPT_BODY_LIMIT_BYTES, AiTranscriptIngestRequest, AiTranscriptIngestResponse,
    AiTranscriptRecord, EVIDENCE_ENVELOPE_VERSION, EvidenceCapabilityCoverage, EvidenceCoverage,
    EvidenceDiagnostic, EvidenceEnvelope, EvidenceSource, ForwardedHookEvent, ForwardedMcpEvent,
    MAX_STRUCTURED_EVENTS_PER_RECORD,
};
use crate::scanner;

/// Aggregate discovery budget across all files in one scan cycle.
const MAX_BATCH_RECORDS: usize = 500;
/// Each POST holds the receiver's SQLite writer for one transaction. Give
/// heartbeats a chance to write even when a backlog fits the byte limit.
const MAX_RECORDS_PER_POST: usize = 50;
/// Local transcript input is hostile filesystem data. Bound both discovery
/// and individual reads before parsing so one malformed session cannot wedge
/// the agent's recurring forwarder.
const MAX_FORWARD_FILES: usize = 1_024;
const MAX_TRANSCRIPT_FILE_BYTES: u64 = 1024 * 1024;
// Claude and Codex embed tool results (and occasionally encoded media) in a
// single JSONL record. Real sessions routinely exceed 64 KiB; keep the read
// finite while leaving enough room for those provider-native records. The
// forwarded message is independently reduced to MAX_FORWARDED_MESSAGE_BYTES.
const MAX_JSONL_LINE_BYTES: usize = 8 * 1024 * 1024;
const OVERSIZED_JSONL_GAP_RECORD: &str =
    r#"{"type":"status","message":"[Cortex skipped an oversized transcript record]"}"#;
const MAX_FORWARDED_MESSAGE_BYTES: usize = 3_000;
const MAX_FORWARDED_IDENTIFIER_BYTES: usize = 512;
const MAX_FORWARDED_TIMESTAMP_BYTES: usize = 128;
const MAX_FORWARD_BODY_BYTES: usize = AI_TRANSCRIPT_BODY_LIMIT_BYTES - 128 * 1024;
const CODEX_PREFIX_METADATA_SCAN_LINES: usize = 200;
const TRANSCRIPT_FORWARDER_ADAPTER_VERSION: &str = "cortex-ai-forwarder-v1";

#[derive(Debug, Clone)]
pub struct AiTranscriptForwardConfig {
    pub roots: Vec<PathBuf>,
    /// Central server base URL, e.g. `http://nashost:3100`.
    pub target: String,
    pub token: Option<String>,
    pub hostname: String,
    pub checkpoint_path: PathBuf,
    pub poll_interval: Duration,
}

impl AiTranscriptForwardConfig {
    pub fn new(target: String, token: Option<String>, checkpoint_path: PathBuf) -> Self {
        Self {
            roots: scanner::default_transcript_roots(),
            target,
            token,
            hostname: crate::hostname::local_hostname(),
            checkpoint_path,
            poll_interval: Duration::from_secs(15),
        }
    }
}

#[path = "ai_transcript_helpers.rs"]
mod helpers;
use helpers::*;

async fn scan_and_forward(
    config: &AiTranscriptForwardConfig,
    client: &reqwest::Client,
    checkpoint: &mut Checkpoint,
) -> Result<usize> {
    let mut files = Vec::new();
    let mut discovery_updates = HashMap::new();
    for root in &config.roots {
        // Bound each configured root independently and rotate that window on
        // subsequent scans. One busy provider must not hide later roots (or
        // its own later sessions) forever.
        let root_key = root.to_string_lossy().to_string();
        let cursor = checkpoint
            .discovery_cursors
            .get(&root_key)
            .map(PathBuf::from);
        let mut root_files = Vec::new();
        if let Err(error) = collect_files_after(root, &mut root_files, cursor.as_deref()) {
            tracing::warn!(
                root = %root.display(),
                error = format!("{error:#}"),
                reason_code = "transcript_discovery_failed",
                "AI transcript root could not be scanned"
            );
            continue;
        }
        if root_files.is_empty() && cursor.is_some() {
            // Reached the end of this stable traversal: wrap so ongoing
            // sessions near the beginning remain observable.
            if let Err(error) = collect_files(root, &mut root_files) {
                tracing::warn!(
                    root = %root.display(),
                    error = format!("{error:#}"),
                    reason_code = "transcript_discovery_failed",
                    "AI transcript root could not be scanned after cursor wrap"
                );
                continue;
            }
        }
        root_files.sort();
        if let Some(last) = root_files.last() {
            discovery_updates.insert(root_key, last.to_string_lossy().to_string());
        }
        files.extend(root_files);
    }
    evict_missing_gemini_failures(
        checkpoint,
        &files
            .iter()
            .map(|path| path.to_string_lossy().to_string())
            .collect(),
    );
    forward_files(config, client, checkpoint, files, discovery_updates).await
}

async fn forward_files(
    config: &AiTranscriptForwardConfig,
    client: &reqwest::Client,
    checkpoint: &mut Checkpoint,
    mut files: Vec<PathBuf>,
    discovery_updates: HashMap<String, String>,
) -> Result<usize> {
    // Surface active work before draining historical backlogs. A path-sorted
    // archive can contain enough records to consume every bounded batch and
    // otherwise keep a newly-written session invisible for many poll cycles.
    // Path remains the deterministic tie-breaker when mtimes match.
    files.sort_by(|left, right| {
        let modified = |path: &Path| fs::metadata(path).and_then(|meta| meta.modified()).ok();
        modified(right)
            .cmp(&modified(left))
            .then_with(|| left.cmp(right))
    });
    files.dedup();

    let now = Instant::now();
    let mut records = Vec::new();
    let mut new_totals: HashMap<String, usize> = HashMap::new();
    let mut new_fingerprints: HashMap<String, String> = HashMap::new();
    let mut new_jsonl_positions: HashMap<String, JsonlUpdate> = HashMap::new();
    for path in &files {
        // Cap the aggregate batch across ALL files, not just per-file — a
        // host with a large never-forwarded backlog (many past sessions)
        // can otherwise blow well past the server's/proxy's request-size
        // limit even with a per-file cap, since MAX_BATCH_RECORDS applied
        // per file still multiplies by however many files have new lines.
        // Files not fully drained this cycle keep their unmodified
        // checkpoint and get picked up on the next poll.
        if records.len() >= MAX_BATCH_RECORDS {
            break;
        }
        let source_kind = forward_source_kind(path);
        let key = path.to_string_lossy().to_string();

        if matches!(source_kind, scanner::SourceKind::GeminiSession) {
            // Gemini sessions are a single whole-file JSON object rewritten
            // (with new messages appended) each turn, not an append-only
            // JSONL stream — there's no byte/line offset to tail. The
            // checkpoint here is a *record index* into `parse_file`'s output
            // instead: re-parse the whole file each cycle and only forward
            // records past however many were already sent. The fingerprint is
            // of that acknowledged logical record prefix, rather than raw
            // bytes: every normal Gemini append rewrites the whole JSON file.
            let mut from_record = checkpoint.files.get(&key).copied().unwrap_or(0);
            let raw = match fs::read_to_string(path) {
                Ok(raw) => raw,
                Err(error) => {
                    tracing::warn!(path = %path.display(), error = format!("{error:#}"), "ai transcript forwarder failed to read gemini file");
                    continue;
                }
            };
            let parsed = match scanner::gemini::parse_file(&raw, path) {
                Ok(parsed) => {
                    checkpoint.gemini_parse_failures.remove(&key);
                    parsed
                }
                Err(error) => {
                    if should_warn_gemini_parse_failure(checkpoint, &key, &raw, Instant::now()) {
                        tracing::warn!(
                            path = %path.display(),
                            error = format!("{error:#}"),
                            unparseable_transcripts = checkpoint.gemini_parse_failures.len(),
                            "ai transcript forwarder failed to parse gemini file — its data is not being forwarded"
                        );
                    }
                    continue;
                }
            };
            if parsed.records.len() < from_record
                || (from_record > 0
                    && checkpoint.fingerprints.get(&key).is_some_and(|previous| {
                        previous != &gemini_prefix_fingerprint(&parsed.records, from_record)
                    }))
            {
                // A shrink or a changed logical prefix means this is a source
                // rewrite/rotation. Replay from zero; exact server receipts
                // suppress unchanged records.
                from_record = 0;
            }
            if parsed.missing_messages || parsed.records.len() <= from_record {
                continue;
            }
            let remaining_budget = MAX_BATCH_RECORDS - records.len();
            let forwarded_through = (from_record + remaining_budget).min(parsed.records.len());
            let fingerprint = gemini_prefix_fingerprint(&parsed.records, forwarded_through);
            let new_records: Vec<_> = parsed
                .records
                .into_iter()
                .skip(from_record)
                .take(remaining_budget)
                .collect();
            // Only advance the checkpoint to how far this cycle actually
            // forwarded — if the global batch cap cut the read short, the
            // remaining tail is picked up next cycle, same as the
            // line-based sources below.
            for (record_index, parsed_record) in new_records.into_iter().enumerate() {
                let revision = format!(
                    "gemini:{}:{}:{}",
                    from_record + record_index,
                    parsed_record.event_kind,
                    parsed_record.message
                );
                records.push(transcript_record(
                    config,
                    path,
                    source_kind,
                    TranscriptRecordDetails {
                        revision,
                        timestamp: parsed_record.timestamp,
                        ai_project: parsed_record.ai_project,
                        ai_session_id: parsed_record.session_id,
                        event_kind: Some(parsed_record.event_kind),
                        message: parsed_record.message,
                        title: parsed_record.session_metadata.title,
                        title_provenance: parsed_record.session_metadata.title_provenance,
                        diagnostics: Vec::new(),
                    },
                ));
            }
            new_totals.insert(key, forwarded_through);
            new_fingerprints.insert(path.to_string_lossy().to_string(), fingerprint);
            continue;
        }

        let resumed = match resume_jsonl_position(path, checkpoint, &key, now) {
            Ok(resumed) => resumed,
            Err(error) => {
                tracing::warn!(
                    path = %path.display(),
                    error = format!("{error:#}"),
                    reason_code = "transcript_cursor_unverifiable",
                    "ai transcript forwarder could not check its cursor; keeping it and retrying next cycle"
                );
                continue;
            }
        };
        let mut from_line = checkpoint.files.get(&key).copied().unwrap_or(0);
        let byte_offset;
        let mut resumed_hasher = None;
        if let Some(resume) = resumed {
            from_line = resume.line;
            byte_offset = resume.byte_offset;
            resumed_hasher = Some(resume.hasher);
        } else {
            // One-time migration for checkpoints written before seekable JSONL
            // positions existed. Preserve the exact historical rewrite check.
            let fingerprint = match file_prefix_fingerprint(path, from_line) {
                Ok(fingerprint) => fingerprint,
                Err(error) => {
                    tracing::warn!(path = %path.display(), error = %error, "ai transcript forwarder failed to fingerprint file");
                    continue;
                }
            };
            if checkpoint
                .fingerprints
                .get(&key)
                .is_some_and(|previous| previous != &fingerprint)
            {
                from_line = 0;
            }
            byte_offset = match jsonl_offset_after_lines(path, from_line) {
                Ok(offset) => offset,
                Err(error) => {
                    tracing::warn!(path = %path.display(), error = %error, "ai transcript forwarder failed to migrate JSONL cursor");
                    continue;
                }
            };
        }
        let mut fallback_project = scanner::project_for_file(source_kind, path);
        let mut fallback_session_id = codex_fallback_session_id(path, source_kind);
        if let Err(error) = seed_codex_prefix_fallbacks(
            path,
            source_kind,
            from_line,
            &mut fallback_project,
            &mut fallback_session_id,
        ) {
            tracing::warn!(
                path = %path.display(),
                error = format!("{error:#}"),
                reason_code = "codex_prefix_recovery_failed",
                "ai transcript forwarder could not recover Codex prefix metadata"
            );
        }
        let codex_home = (source_kind == scanner::SourceKind::CodexSession)
            .then(|| {
                path.ancestors().find(|ancestor| {
                    ancestor.file_name().and_then(|name| name.to_str()) == Some(".codex")
                })
            })
            .flatten();
        let mut supplemental_lookup_session_id = None;
        let mut supplemental_title = None;
        let remaining_budget = MAX_BATCH_RECORDS - records.len();
        let (new_lines, total_lines, acknowledged_offset) = match read_new_lines_from_offset(
            path,
            from_line,
            byte_offset,
            remaining_budget,
        ) {
            Ok(result) => result,
            Err(error) => {
                tracing::warn!(path = %path.display(), error = format!("{error:#}"), "ai transcript forwarder failed to read file");
                continue;
            }
        };
        let file_records_start = records.len();
        for (line_no, line) in &new_lines {
            scanner::update_codex_fallbacks(
                source_kind,
                line,
                &mut fallback_project,
                &mut fallback_session_id,
            );
            match scanner::parse_line_for_source(source_kind, line, path, *line_no) {
                Ok(Some(parsed)) => {
                    let ai_project = parsed
                        .ai_project
                        .as_deref()
                        .or(fallback_project.as_deref())
                        .map(normalize_local_ai_project_path);
                    let ai_session_id = parsed
                        .session_id
                        .clone()
                        .or_else(|| fallback_session_id.as_deref().map(ToString::to_string));
                    if supplemental_lookup_session_id.as_deref() != ai_session_id.as_deref() {
                        supplemental_title = codex_home.zip(ai_session_id.as_deref()).and_then(
                            |(home, session_id)| {
                                scanner::codex::lookup_supplemental_session_title(home, session_id)
                            },
                        );
                        supplemental_lookup_session_id = ai_session_id.clone();
                    }
                    let title = parsed.session_metadata.title.or_else(|| {
                        supplemental_title
                            .as_ref()
                            .map(|metadata| metadata.title.clone())
                    });
                    let title_provenance = parsed.session_metadata.title_provenance.or_else(|| {
                        supplemental_title
                            .as_ref()
                            .map(|metadata| metadata.provenance.clone())
                    });
                    let mut record = transcript_record(
                        config,
                        path,
                        source_kind,
                        TranscriptRecordDetails {
                            revision: format!("line:{line_no}:{line}"),
                            timestamp: parsed.timestamp,
                            ai_project,
                            ai_session_id,
                            event_kind: Some(parsed.event_kind),
                            message: parsed.message,
                            title,
                            title_provenance,
                            diagnostics: Vec::new(),
                        },
                    );
                    attach_structured_events(&mut record, source_kind, line);
                    records.push(record);
                }
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!(
                        path = %path.display(),
                        line = line_no,
                        error = %error,
                        reason_code = "transcript_record_parse_failed",
                        "ai transcript forwarder replaced an unparseable record with a diagnostic"
                    );
                    records.push(transcript_record(
                        config,
                        path,
                        source_kind,
                        TranscriptRecordDetails {
                            revision: format!("parse-gap:{line_no}:{line}"),
                            timestamp: None,
                            ai_project: fallback_project.clone(),
                            ai_session_id: fallback_session_id.clone(),
                            event_kind: Some("parse_gap".to_string()),
                            message: "[Cortex skipped an unparseable transcript record]"
                                .to_string(),
                            title: None,
                            title_provenance: None,
                            diagnostics: vec![EvidenceDiagnostic {
                                code: "malformed_transcript_record".to_string(),
                                detail: Some(format!("line {line_no}")),
                            }],
                        },
                    ));
                }
            }
        }
        let resumed =
            resumed_hasher.map_or_else(|| (Sha256::new(), 0), |hasher| (hasher, byte_offset));
        match acknowledge_jsonl_prefix(
            path,
            checkpoint,
            &key,
            resumed,
            acknowledged_offset,
            total_lines,
            now,
        ) {
            Ok(update) => {
                new_totals.insert(key.clone(), total_lines);
                new_jsonl_positions.insert(key, update);
            }
            Err(error) => {
                // Records sent without their cursor would be sent again next
                // cycle, and every cycle after while the failure persists.
                records.truncate(file_records_start);
                tracing::warn!(
                    path = %path.display(),
                    error = format!("{error:#}"),
                    reason_code = "transcript_cursor_not_advanced",
                    "ai transcript forwarder could not record its cursor; withholding this file's records until next cycle"
                );
                continue;
            }
        }
        if new_lines.is_empty() {
            continue;
        }
    }

    // Even a quiet discovery window must advance its cursor.
    let sent = if records.is_empty() {
        0
    } else {
        send_records(config, client, records).await?
    };
    save_checkpoint_updates(
        &config.checkpoint_path,
        checkpoint,
        &config.roots,
        new_totals,
        new_fingerprints,
        new_jsonl_positions,
        discovery_updates,
    )?;
    Ok(sent)
}

#[path = "ai_transcript_delivery.rs"]
mod delivery;
use delivery::send_records;

#[path = "ai_transcript_skill_recovery.rs"]
mod skill_recovery;
pub use skill_recovery::backfill_codex_skill_reads;

/// Watch before the first scan so changes during a POST remain observable.
pub async fn run(config: AiTranscriptForwardConfig) -> Result<()> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .context("failed to build ai transcript forwarder http client")?;
    let mut checkpoint = load_checkpoint(&config.checkpoint_path)?;
    let (watcher, mut events) = crate::ai_watch::transcript_events(|| {
        tracing::debug!("transcript event overflow; periodic scan will reconcile");
    });
    let mut watcher = watcher
        .inspect_err(|error| tracing::warn!(%error, "transcript notifications unavailable"))
        .ok();
    let mut dirs = std::collections::BTreeSet::new();
    let mut next_scan = tokio::time::Instant::now();
    loop {
        let result = tokio::select! {
            biased;
            _ = tokio::time::sleep_until(next_scan) => {
                if let Some(watcher) = &mut watcher {
                    for root in &config.roots {
                        if root.is_dir() && !dirs.contains(root)
                            && let Err(error) = crate::ai_watch::watch_directory_tree(watcher, root, &mut dirs) {
                            tracing::warn!(%error, "transcript directory watch failed");
                        }
                    }
                }
                let result = scan_and_forward(&config, &client, &mut checkpoint).await;
                next_scan = tokio::time::Instant::now() + config.poll_interval;
                result
            }
            Some(event) = events.recv() => {
                let Some(watcher) = &mut watcher else { continue };
                tokio::time::sleep(Duration::from_millis(150)).await;
                let mut files = Vec::new();
                // Drain only this burst so sustained writes cannot starve recovery.
                let batch = (0..events.len()).filter_map(|_| events.try_recv().ok());
                for event in std::iter::once(event).chain(batch).flatten() {
                    if !event.kind.is_create() && !event.kind.is_modify() {
                        continue;
                    }
                    for path in event.paths {
                        if !path.parent().is_some_and(|dir| dirs.contains(dir))
                            || path.ancestors().skip(1).take_while(|p| dirs.contains(*p)).any(Path::is_symlink)
                            || dirs.contains(&path)
                        {
                            continue;
                        }
                        if path.is_dir()
                            && let Err(error) = crate::ai_watch::watch_directory_tree(watcher, &path, &mut dirs)
                        {
                            tracing::warn!(%error, "new transcript directory watch failed");
                        }
                        if let Err(error) = collect_files(&path, &mut files) {
                            tracing::debug!(%error, "changed transcript unavailable");
                        }
                    }
                }
                if files.is_empty() { continue; }
                forward_files(&config, &client, &mut checkpoint, files, HashMap::new()).await
            }
        };
        match result {
            Ok(0) => {}
            Ok(sent) => tracing::info!(sent, "ai transcript forwarder: batch sent"),
            Err(error) => tracing::warn!(
                error = format!("{error:#}"),
                "ai transcript forward scan failed"
            ),
        }
    }
}

#[cfg(test)]
#[path = "ai_transcript_tests.rs"]
mod tests;
