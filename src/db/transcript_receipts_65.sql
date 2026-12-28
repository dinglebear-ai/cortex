-- Replace the UNIQUE log_id constraint so multiple file generations can share one log.
CREATE TABLE transcript_receipts_new (
   source_record_id TEXT PRIMARY KEY,
   envelope_version INTEGER NOT NULL,
   log_id INTEGER NOT NULL REFERENCES logs(id) ON DELETE CASCADE,
   provider TEXT NOT NULL,
   source_identity TEXT NOT NULL,
   source_epoch TEXT NOT NULL,
   source_revision TEXT NOT NULL,
   received_at TEXT NOT NULL,
   request_fingerprint TEXT,
   envelope_record_id TEXT
);
INSERT INTO transcript_receipts_new
   SELECT source_record_id, envelope_version, log_id, provider, source_identity,
          source_epoch, source_revision, received_at, request_fingerprint, NULL
   FROM ai_transcript_forward_receipts;
DROP TABLE ai_transcript_forward_receipts;
ALTER TABLE transcript_receipts_new RENAME TO ai_transcript_forward_receipts;
CREATE INDEX idx_ai_transcript_forward_receipts_source ON ai_transcript_forward_receipts
   (provider, source_identity, source_epoch, source_revision);
CREATE INDEX idx_ai_transcript_forward_receipts_log ON ai_transcript_forward_receipts(log_id);
