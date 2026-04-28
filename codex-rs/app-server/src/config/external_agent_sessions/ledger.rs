use super::now_unix_seconds;
use codex_external_agent_sessions::ExternalAgentSessionSource;
use codex_external_agent_sessions::session_source_from_path;
use codex_protocol::ThreadId;
use serde::Deserialize;
use serde::Serialize;
use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;

const SESSION_IMPORT_LEDGER_FILE: &str = "external_agent_session_imports.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct ImportedExternalAgentSessionLedger {
    records: Vec<ImportedExternalAgentSessionRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ImportedExternalAgentSessionRecord {
    source_path: PathBuf,
    content_sha256: String,
    imported_thread_id: ThreadId,
    imported_at: i64,
}

pub(crate) fn has_current_session_been_imported(
    codex_home: &Path,
    source_path: &Path,
) -> io::Result<bool> {
    load_import_ledger(codex_home)?.contains_current_source(source_path)
}

pub(crate) fn record_imported_session(
    codex_home: &Path,
    source: &ExternalAgentSessionSource,
    imported_thread_id: ThreadId,
) -> io::Result<()> {
    let mut ledger = load_import_ledger(codex_home)?;
    if ledger.records.iter().any(|record| {
        record.source_path == source.path && record.content_sha256 == source.content_sha256
    }) {
        return Ok(());
    }
    ledger.records.push(ImportedExternalAgentSessionRecord {
        source_path: source.path.clone(),
        content_sha256: source.content_sha256.clone(),
        imported_thread_id,
        imported_at: now_unix_seconds(),
    });
    save_import_ledger(codex_home, &ledger)
}

impl ImportedExternalAgentSessionLedger {
    pub(super) fn contains_current_source(&self, source_path: &Path) -> io::Result<bool> {
        let source = session_source_from_path(source_path)?;
        Ok(self.records.iter().any(|record| {
            record.source_path == source.path && record.content_sha256 == source.content_sha256
        }))
    }
}

pub(super) fn load_import_ledger(
    codex_home: &Path,
) -> io::Result<ImportedExternalAgentSessionLedger> {
    let path = import_ledger_path(codex_home);
    let raw = match fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return Ok(ImportedExternalAgentSessionLedger::default());
        }
        Err(err) => return Err(err),
    };
    serde_json::from_str(&raw).map_err(|err| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid external agent session import ledger: {err}"),
        )
    })
}

fn save_import_ledger(
    codex_home: &Path,
    ledger: &ImportedExternalAgentSessionLedger,
) -> io::Result<()> {
    fs::create_dir_all(codex_home)?;
    let path = import_ledger_path(codex_home);
    let raw = serde_json::to_vec_pretty(ledger).map_err(io::Error::other)?;
    fs::write(path, raw)
}

fn import_ledger_path(codex_home: &Path) -> PathBuf {
    codex_home.join(SESSION_IMPORT_LEDGER_FILE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn records_the_source_hash_from_the_imported_read() {
        let root = TempDir::new().expect("tempdir");
        let session_path = root.path().join("session.jsonl");
        std::fs::write(&session_path, r#"{"type":"user"}"#).expect("write session");
        let imported_source = session_source_from_path(&session_path).expect("source");

        std::fs::write(&session_path, r#"{"type":"user","changed":true}"#).expect("mutate session");
        record_imported_session(root.path(), &imported_source, ThreadId::new())
            .expect("record import");

        assert!(
            !has_current_session_been_imported(root.path(), &session_path).expect("ledger lookup")
        );
    }
}
