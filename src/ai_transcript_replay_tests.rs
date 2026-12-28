use super::*;

fn receipt_v2_fingerprint(record: &serde_json::Value) -> String {
    use sha2::{Digest, Sha256};

    let envelope: EvidenceEnvelope = serde_json::from_value(record["envelope"].clone()).unwrap();
    let mut evidence = scrub_envelope(envelope).unwrap();
    evidence.source.title = None;
    evidence.source.title_provenance = None;
    format!(
        "evidence-v2:sha256:{}",
        hex::encode(Sha256::digest(serde_json::to_vec(&evidence).unwrap()))
    )
}

fn transient_receipt_v3_fingerprint(record: &serde_json::Value) -> String {
    use sha2::{Digest, Sha256};

    let envelope: EvidenceEnvelope = serde_json::from_value(record["envelope"].clone()).unwrap();
    let mut evidence = scrub_envelope(envelope).unwrap();
    evidence.source.title = None;
    evidence.source.title_provenance = None;
    evidence.source.locator.clear();
    format!(
        "evidence-v3:sha256:{}",
        hex::encode(Sha256::digest(serde_json::to_vec(&evidence).unwrap()))
    )
}

#[tokio::test]
async fn codex_role_correction_replays_without_changing_message_evidence() {
    let (app, dir) = test_app(Some("secret"));
    let mut original = sample_record();
    original["envelope"]["source"]["provider"] = json!("codex");
    original["envelope"]["event_kind"] = json!("unknown");
    assert_eq!(
        app.clone()
            .oneshot(transcript_request(
                json!({"records": [original.clone()]}).to_string()
            ))
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    let mut corrected = original;
    corrected["envelope"]["event_kind"] = json!("assistant");
    corrected["envelope"]["source"]["locator"] = json!(format!("sha256:{}", "f".repeat(64)));
    corrected["envelope"]["source"]["title"] = json!("updated display title");
    let body = json!({"records": [corrected.clone()]}).to_string();
    for _ in 0..2 {
        assert_eq!(
            app.clone()
                .oneshot(transcript_request(body.clone()))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
    }
    let conn = rusqlite::Connection::open(dir.path().join("ai-transcript-ingest-test.db")).unwrap();
    let (count, kind): (i64, String) = conn
        .query_row(
            "SELECT COUNT(*), json_extract(MAX(metadata_json), '$.event_kind') FROM logs",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((count, kind.as_str()), (1, "assistant"));

    corrected["envelope"]["message"] = json!("changed transcript evidence");
    assert_eq!(
        app.oneshot(transcript_request(
            json!({"records": [corrected]}).to_string()
        ))
        .await
        .unwrap()
        .status(),
        StatusCode::CONFLICT
    );
}

#[tokio::test]
async fn codex_project_normalization_change_preserves_canonical_project() {
    let (app, dir) = test_app(Some("secret"));
    let mut original = sample_record();
    original["envelope"]["source"]["provider"] = json!("codex");
    original["envelope"]["event_kind"] = json!("status");
    let old_project = original["envelope"]["ai_project"].clone();
    let original_locator = original["envelope"]["source"]["locator"].clone();
    let v3 = transient_receipt_v3_fingerprint(&original);
    assert_eq!(
        app.clone()
            .oneshot(transcript_request(
                json!({"records": [original.clone()]}).to_string()
            ))
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    let conn = rusqlite::Connection::open(dir.path().join("ai-transcript-ingest-test.db")).unwrap();
    conn.execute(
        "UPDATE ai_transcript_forward_receipts SET request_fingerprint = ?1",
        [&v3],
    )
    .unwrap();
    let mut replay = original;
    replay["envelope"]["ai_project"] = json!("project:sha256:deleted-worktree-path");
    replay["envelope"]["source"]["locator"] = json!(format!("sha256:{}", "f".repeat(64)));
    let body = json!({"records": [replay.clone()]}).to_string();
    for iteration in 0..2 {
        assert_eq!(
            app.clone()
                .oneshot(transcript_request(body.clone()))
                .await
                .unwrap()
                .status(),
            StatusCode::OK,
            "replay iteration {iteration}"
        );
    }
    let (project, log_count, fingerprint): (String, i64, String) = conn
        .query_row(
            "SELECT l.ai_project, (SELECT COUNT(*) FROM logs), r.request_fingerprint
             FROM ai_transcript_forward_receipts r JOIN logs l ON l.id = r.log_id",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(project, old_project.as_str().unwrap());
    assert_eq!(log_count, 1);
    let mut canonical_replay = replay.clone();
    canonical_replay["envelope"]["source"]["locator"] = original_locator;
    canonical_replay["envelope"]["ai_project"] = old_project.clone();
    assert_eq!(fingerprint, receipt_v2_fingerprint(&canonical_replay));

    replay["envelope"]["message"] = json!("different transcript evidence");
    assert_eq!(
        app.oneshot(transcript_request(json!({"records": [replay]}).to_string()))
            .await
            .unwrap()
            .status(),
        StatusCode::CONFLICT
    );
}

#[tokio::test]
async fn codex_project_replays_can_return_to_the_preserved_canonical_project() {
    let (app, dir) = test_app(Some("secret"));
    let mut original = sample_record();
    original["envelope"]["source"]["provider"] = json!("codex");
    original["envelope"]["event_kind"] = json!("unknown");
    let canonical_project = original["envelope"]["ai_project"].clone();
    for (project, kind) in [
        (canonical_project.clone(), "unknown"),
        (json!("project:sha256:deleted-worktree"), "user"),
        (canonical_project.clone(), "user"),
        (json!("project:sha256:another-archive"), "user"),
        (canonical_project.clone(), "user"),
    ] {
        let mut record = original.clone();
        record["envelope"]["ai_project"] = project;
        record["envelope"]["event_kind"] = json!(kind);
        let response = app
            .clone()
            .oneshot(transcript_request(json!({"records": [record]}).to_string()))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
    let conn = rusqlite::Connection::open(dir.path().join("ai-transcript-ingest-test.db")).unwrap();
    let (count, project, kind, fingerprint): (i64, String, String, String) = conn.query_row(
        "SELECT COUNT(*), l.ai_project, json_extract(l.metadata_json, '$.event_kind'), r.request_fingerprint
         FROM logs l JOIN ai_transcript_forward_receipts r ON r.log_id = l.id", [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    ).unwrap();
    assert_eq!(count, 1);
    assert_eq!(project, canonical_project.as_str().unwrap());
    assert_eq!(kind, "user");
    original["envelope"]["event_kind"] = json!("user");
    assert_eq!(fingerprint, receipt_v2_fingerprint(&original));
}

#[tokio::test]
async fn codex_reparse_accepts_only_equivalent_message_and_metadata() {
    use sha2::Digest;
    let (app, dir) = test_app(Some("secret"));
    let mut original = sample_record();
    original["envelope"]["source"]["provider"] = json!("codex");
    original["envelope"]["event_kind"] = json!("unknown");
    original["envelope"]["message"] = json!("one two three");
    let old_project = original["envelope"]["ai_project"].clone();
    let old_locator = original["envelope"]["source"]["locator"].clone();
    let mut historical_envelope = scrub_envelope(
        serde_json::from_value::<EvidenceEnvelope>(original["envelope"].clone()).unwrap(),
    )
    .unwrap();
    historical_envelope.message = "one\ntwo three".to_string();
    historical_envelope.source.title = None;
    historical_envelope.source.title_provenance = None;
    historical_envelope.source.locator.clear();
    let v3 = format!(
        "evidence-v3:sha256:{}",
        hex::encode(sha2::Sha256::digest(
            serde_json::to_vec(&historical_envelope).unwrap()
        ))
    );
    assert_eq!(
        app.clone()
            .oneshot(transcript_request(
                json!({"records": [original.clone()]}).to_string()
            ))
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let conn = rusqlite::Connection::open(dir.path().join("ai-transcript-ingest-test.db")).unwrap();
    conn.execute(
        "UPDATE ai_transcript_forward_receipts SET request_fingerprint = ?1",
        [&v3],
    )
    .unwrap();
    conn.execute(
        "UPDATE logs SET message = 'one' || char(10) || 'two three'",
        [],
    )
    .unwrap();

    let mut replay = original;
    replay["envelope"]["event_kind"] = json!("user");
    replay["envelope"]["ai_project"] = json!("project:sha256:deleted-worktree-path");
    replay["envelope"]["message"] = json!("one two three");
    replay["envelope"]["source"]["locator"] = json!(format!("sha256:{}", "f".repeat(64)));
    let body = json!({"records": [replay.clone()]}).to_string();
    for _ in 0..2 {
        assert_eq!(
            app.clone()
                .oneshot(transcript_request(body.clone()))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
    }
    let (project, message, kind, fingerprint): (String, String, String, String) = conn
        .query_row(
            "SELECT l.ai_project, l.message, json_extract(l.metadata_json, '$.event_kind'),
                    r.request_fingerprint
             FROM ai_transcript_forward_receipts r JOIN logs l ON l.id = r.log_id",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(project, old_project.as_str().unwrap());
    assert_eq!(message, "one two three");
    assert_eq!(kind, "user");
    let mut canonical_replay = replay.clone();
    canonical_replay["envelope"]["source"]["locator"] = old_locator;
    canonical_replay["envelope"]["ai_project"] = old_project.clone();
    assert_eq!(fingerprint, receipt_v2_fingerprint(&canonical_replay));

    replay["envelope"]["message"] = json!("one two changed");
    assert_eq!(
        app.oneshot(transcript_request(json!({"records": [replay]}).to_string()))
            .await
            .unwrap()
            .status(),
        StatusCode::CONFLICT
    );
}

#[tokio::test]
async fn codex_reparse_accepts_joint_role_and_project_drift() {
    let (app, dir) = test_app(Some("secret"));
    let mut original = sample_record();
    original["envelope"]["source"]["provider"] = json!("codex");
    original["envelope"]["event_kind"] = json!("unknown");
    original["envelope"]["message"] = json!("one two three");
    let old_project = original["envelope"]["ai_project"].clone();
    let v3 = transient_receipt_v3_fingerprint(&original);
    assert_eq!(
        app.clone()
            .oneshot(transcript_request(
                json!({"records": [original.clone()]}).to_string()
            ))
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let conn = rusqlite::Connection::open(dir.path().join("ai-transcript-ingest-test.db")).unwrap();
    conn.execute(
        "UPDATE ai_transcript_forward_receipts SET request_fingerprint = ?1",
        [&v3],
    )
    .unwrap();
    let mut replay = original;
    replay["envelope"]["event_kind"] = json!("user");
    replay["envelope"]["ai_project"] = json!("project:sha256:deleted-worktree-path");
    replay["envelope"]["message"] = json!("one\ntwo three");
    assert_eq!(
        app.oneshot(transcript_request(json!({"records": [replay]}).to_string()))
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let (project, message, kind): (String, String, String) = conn
        .query_row(
            "SELECT ai_project, message, json_extract(metadata_json, '$.event_kind') FROM logs",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(project, old_project.as_str().unwrap());
    assert_eq!(message, "one two three");
    assert_eq!(kind, "user");
}

#[tokio::test]
async fn archived_transcript_replay_accepts_changed_locator_and_preserves_v2_receipt() {
    let (app, dir) = test_app(Some("secret"));
    let original = sample_record();
    let original_v2 = receipt_v2_fingerprint(&original);

    let first = app
        .clone()
        .oneshot(transcript_request(
            json!({"records": [original]}).to_string(),
        ))
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);

    let conn = rusqlite::Connection::open(dir.path().join("ai-transcript-ingest-test.db")).unwrap();
    let fingerprint: String = conn
        .query_row(
            "SELECT request_fingerprint FROM ai_transcript_forward_receipts",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(fingerprint, original_v2);

    for locator in ["f", "1"] {
        let mut archived = sample_record();
        archived["envelope"]["source"]["locator"] = json!(format!("sha256:{}", locator.repeat(64)));
        let replay = app
            .clone()
            .oneshot(transcript_request(
                json!({"records": [archived]}).to_string(),
            ))
            .await
            .unwrap();
        assert_eq!(replay.status(), StatusCode::OK);
        let body = axum::body::to_bytes(replay.into_body(), usize::MAX)
            .await
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["receipts"][0]["disposition"], "duplicate");
    }

    let fingerprint: String = conn
        .query_row(
            "SELECT request_fingerprint FROM ai_transcript_forward_receipts",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(fingerprint, original_v2);

    let mut changed_evidence = sample_record();
    changed_evidence["envelope"]["source"]["locator"] = json!(format!("sha256:{}", "1".repeat(64)));
    changed_evidence["envelope"]["message"] = json!("different evidence");
    let conflict = app
        .oneshot(transcript_request(
            json!({"records": [changed_evidence]}).to_string(),
        ))
        .await
        .unwrap();
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    let (log_count, fingerprint): (i64, String) = conn
        .query_row(
            "SELECT (SELECT COUNT(*) FROM logs), request_fingerprint
             FROM ai_transcript_forward_receipts",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(log_count, 1);
    assert_eq!(fingerprint, original_v2);
}

#[tokio::test]
async fn transient_v3_receipt_rebinds_to_rollback_safe_v2() {
    let (app, dir) = test_app(Some("secret"));
    let original = sample_record();
    let original_v2 = receipt_v2_fingerprint(&original);
    let transient_v3 = transient_receipt_v3_fingerprint(&original);

    let first = app
        .clone()
        .oneshot(transcript_request(
            json!({"records": [original]}).to_string(),
        ))
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);

    let conn = rusqlite::Connection::open(dir.path().join("ai-transcript-ingest-test.db")).unwrap();
    conn.execute(
        "UPDATE ai_transcript_forward_receipts SET request_fingerprint = ?1",
        [&transient_v3],
    )
    .unwrap();

    let mut changed = sample_record();
    changed["envelope"]["message"] = json!("changed transient v3 evidence");
    let conflict = app
        .clone()
        .oneshot(transcript_request(
            json!({"records": [changed]}).to_string(),
        ))
        .await
        .unwrap();
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    let fingerprint: String = conn
        .query_row(
            "SELECT request_fingerprint FROM ai_transcript_forward_receipts",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(fingerprint, transient_v3);

    let mut archived = sample_record();
    archived["envelope"]["source"]["locator"] = json!(format!("sha256:{}", "f".repeat(64)));
    let replay = app
        .clone()
        .oneshot(transcript_request(
            json!({"records": [archived]}).to_string(),
        ))
        .await
        .unwrap();
    assert_eq!(replay.status(), StatusCode::OK);

    let fingerprint: String = conn
        .query_row(
            "SELECT request_fingerprint FROM ai_transcript_forward_receipts",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(fingerprint, original_v2);

    let mut moved_again = sample_record();
    moved_again["envelope"]["source"]["locator"] = json!(format!("sha256:{}", "1".repeat(64)));
    let replay = app
        .oneshot(transcript_request(
            json!({"records": [moved_again]}).to_string(),
        ))
        .await
        .unwrap();
    assert_eq!(replay.status(), StatusCode::OK);
}

#[tokio::test]
async fn legacy_null_fingerprint_receipt_accepts_locator_move_and_rebinds_v2() {
    let (app, dir) = test_app(Some("secret"));
    let original = sample_record();
    let original_v2 = receipt_v2_fingerprint(&original);

    let first = app
        .clone()
        .oneshot(transcript_request(
            json!({"records": [original]}).to_string(),
        ))
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);

    let conn = rusqlite::Connection::open(dir.path().join("ai-transcript-ingest-test.db")).unwrap();
    conn.execute(
        "UPDATE ai_transcript_forward_receipts SET request_fingerprint = NULL",
        [],
    )
    .unwrap();

    let mut archived = sample_record();
    archived["envelope"]["source"]["locator"] = json!(format!("sha256:{}", "f".repeat(64)));
    let replay = app
        .clone()
        .oneshot(transcript_request(
            json!({"records": [archived]}).to_string(),
        ))
        .await
        .unwrap();
    assert_eq!(replay.status(), StatusCode::OK);

    let fingerprint: String = conn
        .query_row(
            "SELECT request_fingerprint FROM ai_transcript_forward_receipts",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(fingerprint, original_v2);
}

#[tokio::test]
async fn title_changes_and_missing_metadata_are_duplicate_replays() {
    let (app, dir) = test_app(Some("secret"));
    for title in [Some("Before"), Some("After"), None] {
        let mut record = sample_record();
        record["envelope"]["source"]["title"] = json!(title);
        record["envelope"]["source"]["title_provenance"] = json!(title.map(|_| "codex_state"));
        let response = app
            .clone()
            .oneshot(transcript_request(json!({"records": [record]}).to_string()))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        if title != Some("Before") {
            assert_eq!(body["receipts"][0]["disposition"], "duplicate");
        }
    }
    let conn = rusqlite::Connection::open(dir.path().join("ai-transcript-ingest-test.db")).unwrap();
    assert_eq!(
        conn.query_row("SELECT COUNT(*) FROM logs", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[tokio::test]
async fn old_full_envelope_receipt_accepts_title_and_locator_changes_but_not_evidence_changes() {
    check_old_receipt_replay(false).await;
    check_old_receipt_replay(true).await;
}

async fn check_old_receipt_replay(timestamp_absent: bool) {
    use sha2::{Digest, Sha256};
    let (app, dir) = test_app(Some("secret"));
    let mut original = sample_record();
    if timestamp_absent {
        original["envelope"]["timestamp"] = serde_json::Value::Null;
    }
    let expected_v2 = receipt_v2_fingerprint(&original);
    let envelope: EvidenceEnvelope = serde_json::from_value(original["envelope"].clone()).unwrap();
    let scrubbed = scrub_envelope(envelope).unwrap();
    let old_hash = format!(
        "sha256:{}",
        hex::encode(Sha256::digest(serde_json::to_vec(&scrubbed).unwrap()))
    );
    let first = app
        .clone()
        .oneshot(transcript_request(
            json!({"records": [original]}).to_string(),
        ))
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    let conn = rusqlite::Connection::open(dir.path().join("ai-transcript-ingest-test.db")).unwrap();
    conn.execute(
        "UPDATE ai_transcript_forward_receipts SET request_fingerprint = ?1",
        [&old_hash],
    )
    .unwrap();
    // Bounded canonical metadata may be unavailable; an exact old request
    // must still be a duplicate, using its stored fingerprint as proof.
    let metadata: String = conn
        .query_row("SELECT metadata_json FROM logs", [], |r| r.get(0))
        .unwrap();
    conn.execute(
        "UPDATE logs SET metadata_json = '{\"metadata_truncated\":true}'",
        [],
    )
    .unwrap();
    let exact = app
        .clone()
        .oneshot(transcript_request(
            json!({"records": [original.clone()]}).to_string(),
        ))
        .await
        .unwrap();
    assert_eq!(exact.status(), StatusCode::OK);
    conn.execute("UPDATE logs SET metadata_json = ?1", [metadata])
        .unwrap();
    // Restore the old receipt to independently qualify title-change upgrade.
    conn.execute(
        "UPDATE ai_transcript_forward_receipts SET request_fingerprint = ?1",
        [&old_hash],
    )
    .unwrap();
    let mut replay = sample_record();
    if timestamp_absent {
        replay["envelope"]["timestamp"] = serde_json::Value::Null;
    }
    replay["envelope"]["source"]["title"] = json!("Renamed");
    replay["envelope"]["source"]["locator"] = json!(format!("sha256:{}", "f".repeat(64)));
    let renamed = app
        .clone()
        .oneshot(transcript_request(
            json!({"records": [replay.clone()]}).to_string(),
        ))
        .await
        .unwrap();
    assert_eq!(renamed.status(), StatusCode::OK);
    let rebound: String = conn
        .query_row(
            "SELECT request_fingerprint FROM ai_transcript_forward_receipts",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(rebound, expected_v2);
    replay["envelope"]["message"] = json!("different evidence");
    let changed = app
        .oneshot(transcript_request(json!({"records": [replay]}).to_string()))
        .await
        .unwrap();
    assert_eq!(changed.status(), StatusCode::CONFLICT);
}

#[test]
fn historical_replay_after_file_replacement_requires_identical_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let pool = db::init_pool(&StorageConfig::for_test(dir.path().join("test.db"))).unwrap();
    let send = |record: Value, principal: &str| {
        insert_envelopes_with_receipts(
            &pool,
            vec![serde_json::from_value(record).unwrap()],
            principal.to_owned(),
            SocketAddr::from(([127, 0, 0, 1], 41000)),
        )
        .unwrap()
        .remove(0)
    };
    let mut original = sample_record();
    original["envelope"]["source"]["provider"] = "codex".into();
    assert_eq!(
        send(original.clone(), "first").disposition,
        ReceiptDisposition::Accepted
    );
    let mut replay = original.clone();
    let id = format!("sha256:{}", "1".repeat(64));
    replay["envelope"]["source_record_id"] = id.clone().into();
    replay["envelope"]["source"]["source_epoch"] = format!("sha256:{}", "2".repeat(64)).into();
    for _ in 0..2 {
        let receipt = send(replay.clone(), "first");
        assert_eq!(receipt.source_record_id, id);
        assert_eq!(receipt.disposition, ReceiptDisposition::Duplicate);
    }
    let mut conflict = replay.clone();
    conflict["envelope"]["message"] = "conflicting replacement".into();
    assert!(
        insert_envelopes_with_receipts(
            &pool,
            vec![serde_json::from_value(conflict).unwrap()],
            "first".to_owned(),
            SocketAddr::from(([127, 0, 0, 1], 41000)),
        )
        .unwrap_err()
        .is::<IdempotencyConflict>()
    );
    assert_eq!(
        send(original, "first").disposition,
        ReceiptDisposition::Duplicate
    );
    pool.get()
        .unwrap()
        .execute(
            "DELETE FROM ai_transcript_forward_receipts WHERE envelope_record_id IS NULL",
            [],
        )
        .unwrap();
    let mut third = replay.clone();
    third["envelope"]["source_record_id"] = format!("sha256:{}", "5".repeat(64)).into();
    third["envelope"]["source"]["source_epoch"] = format!("sha256:{}", "6".repeat(64)).into();
    assert_eq!(
        send(third, "first").disposition,
        ReceiptDisposition::Duplicate
    );
    assert_eq!(
        send(replay.clone(), "second").disposition,
        ReceiptDisposition::Accepted
    );
    for (index, (field, value)) in [
        ("/envelope/timestamp", "2026-07-10T00:00:00Z".to_owned()),
        ("/envelope/source/provider", "claude".to_owned()),
        (
            "/envelope/source/source_revision",
            format!("sha256:{}", "3".repeat(64)),
        ),
        ("/envelope/message", "changed".to_owned()),
        ("/envelope/hostname", "other".to_owned()),
        ("/envelope/ai_session_id", "other-session".to_owned()),
        (
            "/envelope/source/locator",
            format!("sha256:{}", "4".repeat(64)),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let mut distinct = replay.clone();
        distinct["envelope"]["source_record_id"] = format!("sha256:{:064x}", index + 10).into();
        *distinct.pointer_mut(field).unwrap() = value.into();
        assert_eq!(
            send(distinct, "first").disposition,
            ReceiptDisposition::Accepted,
            "{field}"
        );
    }
    let conn = pool.get().unwrap();
    let logs: i64 = conn
        .query_row("SELECT count(*) FROM logs", [], |row| row.get(0))
        .unwrap();
    assert_eq!(logs, 9);
}

#[test]
fn historical_replay_after_shared_receipt_expiry_rebinds_the_retained_log() {
    let dir = tempfile::tempdir().unwrap();
    let pool = db::init_pool(&StorageConfig::for_test(dir.path().join("test.db"))).unwrap();
    let send = |record: &Value, principal| {
        insert_envelopes_with_principal(
            &pool,
            vec![serde_json::from_value(record.clone()).unwrap()],
            principal,
            SocketAddr::from(([127, 0, 0, 1], 41000)),
        )
        .map(|mut receipts| receipts.remove(0))
    };
    let mut record = sample_record();
    record["envelope"]["source"]["provider"] = "codex".into();
    record["envelope"]["event_kind"] = json!("codex_skill_read");
    record["envelope"]["message"] = json!(r#"{"cortex_skill_read":"review"}"#);
    let shared = ForwardingPrincipal::SharedBearer;
    assert_eq!(
        send(&record, shared.clone()).unwrap().disposition,
        ReceiptDisposition::Accepted
    );
    let conn = rusqlite::Connection::open(dir.path().join("test.db")).unwrap();
    let original: i64 = conn
        .query_row("SELECT id FROM logs", [], |row| row.get(0))
        .unwrap();
    conn.execute(
        "UPDATE ai_transcript_forward_receipts SET received_at = datetime('now', '-8 days')",
        [],
    )
    .unwrap();
    assert_eq!(db::purge_forward_receipts(&pool, 10).unwrap(), 1);
    let id = format!("sha256:{}", "1".repeat(64));
    record["envelope"]["source_record_id"] = id.clone().into();
    record["envelope"]["source"]["source_epoch"] = format!("sha256:{}", "2".repeat(64)).into();
    assert_eq!(
        send(&record, ForwardingPrincipal::Named("device".into()))
            .unwrap()
            .disposition,
        ReceiptDisposition::Accepted
    );
    record["envelope"]["source"]["title"] = json!("Renamed session");
    record["envelope"]["source"]["title_provenance"] = json!("codex_state");
    record["envelope"]["mcp_events"] = json!([{
        "call_id": format!("sha256:{}", "3".repeat(64)),
        "tool_name": "mcp__labby__search", "event_kind": "call"
    }]);
    conn.execute_batch(
        "CREATE TRIGGER reject_skill BEFORE INSERT ON ai_skill_events
         BEGIN SELECT RAISE(ABORT, 'duplicate skill'); END;",
    )
    .unwrap();
    for _ in 0..2 {
        let receipt = send(&record, shared.clone()).unwrap();
        assert_eq!(receipt.source_record_id, id);
        assert_eq!(receipt.disposition, ReceiptDisposition::Duplicate);
    }
    assert_eq!(
        conn.query_row(
            "SELECT count(*) FROM ai_mcp_events WHERE call_log_id=?1",
            [original],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    let rebound: i64 = conn
        .query_row(
            "SELECT log_id FROM ai_transcript_forward_receipts WHERE source_record_id = ?1",
            [&id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(rebound, original);
    record["envelope"]["message"] = "different".into();
    assert!(
        send(&record, shared)
            .unwrap_err()
            .is::<IdempotencyConflict>()
    );
    assert_eq!(
        conn.query_row("SELECT count(*) FROM logs", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        2
    );
}
