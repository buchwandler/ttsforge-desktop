use serde::Serialize;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

pub(crate) const LOG_LIMIT: u64 = 5 * 1024 * 1024;
pub(crate) const LOG_RETENTION: usize = 4;
const PROCESS_OUTPUT_LIMIT: usize = 16 * 1024;

pub(crate) struct RotatingLog {
    path: PathBuf,
    file: Option<File>,
}

pub(crate) type SharedLog = Arc<Mutex<RotatingLog>>;

impl RotatingLog {
    pub(crate) fn open(path: PathBuf) -> std::io::Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        Ok(Self {
            path,
            file: Some(file),
        })
    }

    pub(crate) fn write_line(&mut self, line: &str) -> std::io::Result<()> {
        let mut bytes = format!("{line}\n").into_bytes();
        if bytes.len() > LOG_LIMIT as usize {
            bytes.truncate(LOG_LIMIT as usize - 1);
            bytes.push(b'\n');
        }
        let size = fs::metadata(&self.path)
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        if size > 0 && size + bytes.len() as u64 > LOG_LIMIT {
            self.rotate()?;
        }
        self.file
            .as_mut()
            .expect("log file is open")
            .write_all(&bytes)
    }

    fn rotate(&mut self) -> std::io::Result<()> {
        if let Some(mut file) = self.file.take() {
            file.flush()?;
        }
        for index in (1..=LOG_RETENTION).rev() {
            let source = rotated_path(&self.path, index);
            if index == LOG_RETENTION {
                if source.exists() {
                    fs::remove_file(source)?;
                }
            } else if source.exists() {
                fs::rename(&source, rotated_path(&self.path, index + 1))?;
            }
        }
        if self.path.exists() {
            fs::rename(&self.path, rotated_path(&self.path, 1))?;
        }
        self.file = Some(
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)?,
        );
        Ok(())
    }
}

fn rotated_path(path: &Path, index: usize) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".{index}"));
    PathBuf::from(name)
}

pub(crate) fn log_line(log: &SharedLog, stream: &str, line: &str, token: &str) {
    log_line_with_secrets(log, stream, line, &[token]);
}

pub(crate) fn log_line_with_secrets(log: &SharedLog, stream: &str, line: &str, secrets: &[&str]) {
    let line = secrets
        .iter()
        .filter(|secret| !secret.is_empty())
        .fold(line.to_owned(), |line, secret| {
            line.replace(secret, "[REDACTED]")
        });
    if let Ok(mut log) = log.lock() {
        let _ = log.write_line(&format!("[{stream}] {line}"));
    }
}

pub(crate) fn write_event(
    log: &SharedLog,
    stage: &str,
    status: &str,
    details: &str,
) -> Result<(), String> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let details = details.replace('\r', " ").replace('\n', " ");
    let line = format!("timestamp={timestamp} stage={stage} status={status} {details}");
    log.lock()
        .map_err(|_| "Runtime diagnostic log lock is poisoned.".to_string())?
        .write_line(&line)
        .map_err(|error| format!("Cannot write runtime diagnostic log: {error}"))
}

pub(crate) fn bounded_output(output: &[u8]) -> String {
    let length = output.len().min(PROCESS_OUTPUT_LIMIT);
    let mut text = String::from_utf8_lossy(&output[..length]).into_owned();
    if output.len() > PROCESS_OUTPUT_LIMIT {
        text.push_str("\n[output truncated]");
    }
    text
}

pub(crate) fn write_process_output(
    log: &SharedLog,
    stage: &str,
    stream: &str,
    output: &[u8],
) -> Result<(), String> {
    let text = bounded_output(output);
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        write_event(log, stage, stream, line.trim_end())?;
    }
    Ok(())
}

pub(crate) fn runtime_log_path(app_data: &Path) -> PathBuf {
    app_data.join("logs").join("runtime.log")
}

pub(crate) fn backend_log_path(app_data: &Path) -> PathBuf {
    app_data.join("server").join("logs").join("backend.log")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DiagnosticLogInfo {
    pub directory: String,
    pub runtime_log: String,
    pub runtime_log_exists: bool,
    pub runtime_log_bytes: Option<u64>,
    pub backend_log: String,
    pub backend_log_exists: bool,
    pub backend_log_bytes: Option<u64>,
}

pub(crate) fn diagnostic_log_info(app: &AppHandle) -> Result<DiagnosticLogInfo, String> {
    let app_data = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("Cannot resolve application data directory: {error}"))?;
    Ok(diagnostic_log_info_for(&app_data))
}

fn diagnostic_log_info_for(app_data: &Path) -> DiagnosticLogInfo {
    let directory = app_data.join("logs");
    let runtime_log = runtime_log_path(app_data);
    let backend_log = backend_log_path(app_data);
    let runtime_log_bytes = fs::metadata(&runtime_log)
        .ok()
        .map(|metadata| metadata.len());
    let backend_log_bytes = fs::metadata(&backend_log)
        .ok()
        .map(|metadata| metadata.len());
    DiagnosticLogInfo {
        directory: directory.display().to_string(),
        runtime_log: runtime_log.display().to_string(),
        runtime_log_exists: runtime_log_bytes.is_some(),
        runtime_log_bytes,
        backend_log: backend_log.display().to_string(),
        backend_log_exists: backend_log_bytes.is_some(),
        backend_log_bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        backend_log_path, diagnostic_log_info_for, log_line_with_secrets, runtime_log_path,
        write_event, write_process_output, RotatingLog, SharedLog, LOG_LIMIT,
    };
    use std::fs;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn test_directory(label: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ttsforge-{label}-{}-{nonce}", std::process::id()))
    }

    fn shared_log(path: PathBuf) -> SharedLog {
        Arc::new(Mutex::new(RotatingLog::open(path).unwrap()))
    }

    #[test]
    fn rotates_bounded_log_files() {
        let dir = test_directory("log-rotation");
        let path = dir.join("backend.log");
        let mut log = RotatingLog::open(path.clone()).unwrap();
        log.write_line(&"x".repeat(LOG_LIMIT as usize + 1)).unwrap();
        log.write_line("new entry").unwrap();
        assert!(path.exists());
        assert!(path.with_extension("log.1").exists());
        drop(log);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn backend_log_redacts_auth_tokens_and_provider_keys() {
        let dir = test_directory("log-redaction");
        let path = dir.join("backend.log");
        let log = shared_log(path.clone());
        log_line_with_secrets(
            &log,
            "stdout",
            "credential=secret-value provider=mimo-secret",
            &["secret-value", "mimo-secret"],
        );
        drop(log);
        let contents = fs::read_to_string(path).unwrap();
        assert!(contents.contains("[REDACTED]"));
        assert!(!contents.contains("secret-value"));
        assert!(!contents.contains("mimo-secret"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_ffmpeg_output_is_persisted_and_bounded() {
        let dir = test_directory("runtime-failure");
        let path = runtime_log_path(&dir);
        let log = shared_log(path.clone());
        let mut stderr = b"download failed: unavailable\n".to_vec();
        stderr.resize(20 * 1024, b'x');
        write_event(&log, "ffmpeg_fetch", "failure", "exit_status=1").unwrap();
        write_process_output(&log, "ffmpeg_fetch", "stderr", &stderr).unwrap();
        drop(log);
        let contents = fs::read_to_string(path).unwrap();
        assert!(contents.contains("stage=ffmpeg_fetch status=failure exit_status=1"));
        assert!(contents.contains("status=stderr download failed: unavailable"));
        assert!(contents.contains("status=stderr [output truncated]"));
        assert!(contents.len() < 17 * 1024);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn runtime_log_survives_runtime_removal() {
        let app_data = test_directory("runtime-removal");
        let runtime = app_data.join("runtime");
        fs::create_dir_all(&runtime).unwrap();
        let log_path = runtime_log_path(&app_data);
        let mut log = RotatingLog::open(log_path.clone()).unwrap();
        log.write_line("runtime installation failed").unwrap();
        drop(log);
        fs::remove_dir_all(runtime).unwrap();
        assert!(log_path.is_file());
        fs::remove_dir_all(app_data).unwrap();
    }

    #[test]
    fn diagnostic_metadata_reports_only_known_log_paths_and_sizes() {
        let app_data = test_directory("log-metadata");
        let runtime_log = runtime_log_path(&app_data);
        let backend_log = backend_log_path(&app_data);
        fs::create_dir_all(runtime_log.parent().unwrap()).unwrap();
        fs::create_dir_all(backend_log.parent().unwrap()).unwrap();
        fs::write(&runtime_log, b"runtime").unwrap();
        fs::write(&backend_log, b"backend-log").unwrap();

        let info = diagnostic_log_info_for(&app_data);
        assert!(info.runtime_log_exists);
        assert_eq!(info.runtime_log_bytes, Some(7));
        assert!(info.backend_log_exists);
        assert_eq!(info.backend_log_bytes, Some(11));
        assert_eq!(info.runtime_log, runtime_log.display().to_string());
        assert_eq!(info.backend_log, backend_log.display().to_string());
        fs::remove_dir_all(app_data).unwrap();
    }
}
