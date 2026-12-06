use serde::Serialize;
use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};
use tauri_plugin_shell::ShellExt;

use crate::logging::{self, SharedLog};

#[derive(serde::Deserialize)]
struct RuntimeManifest {
    schema: u32,
    python: String,
    ttsforge_version: String,
    ttsforge_extra: String,
    readio_min_version: String,
    static_ffmpeg_version: String,
    api_version: u32,
}

impl RuntimeManifest {
    fn ttsforge_requirement(&self) -> String {
        format!(
            "ttsforge[{}]=={}",
            self.ttsforge_extra, self.ttsforge_version
        )
    }
}

fn runtime_manifest() -> RuntimeManifest {
    let manifest: RuntimeManifest =
        toml::from_str(include_str!("../../runtime/runtime-manifest.toml"))
            .expect("runtime manifest must be valid");
    assert_eq!(manifest.schema, 3, "unsupported runtime manifest schema");
    manifest
}

pub fn api_version() -> u32 {
    runtime_manifest().api_version
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStatus {
    pub installed: bool,
    pub runtime_dir: Option<String>,
    pub python_version: Option<String>,
    pub python_required_version: String,
    pub ttsforge_version: Option<String>,
    pub ttsforge_required_version: String,
    pub readio_version: Option<String>,
    pub readio_min_version: String,
    pub readio_compatible: bool,
    pub ffmpeg_available: bool,
    pub ffprobe_available: bool,
    pub document_adapter_available: bool,
    pub specialist_versions: BTreeMap<String, Option<String>>,
    pub runtime_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
    pub message: String,
}

#[derive(serde::Deserialize)]
struct RuntimeProbe {
    python_version: String,
    packages: BTreeMap<String, Option<String>>,
    document_adapter_available: bool,
}

const SPECIALIST_PACKAGES: &[&str] = &[
    "ssmdconvert",
    "ssmd",
    "utterplan",
    "voicerender",
    "audiocompose",
    "audioexport",
];

impl RuntimeStatus {
    fn incomplete(
        manifest: &RuntimeManifest,
        runtime_dir: Option<String>,
        runtime_bytes: Option<u64>,
        free_bytes: Option<u64>,
        message: String,
    ) -> Self {
        let specialist_versions = SPECIALIST_PACKAGES
            .iter()
            .map(|name| ((*name).to_string(), None))
            .collect();
        Self {
            installed: false,
            runtime_dir,
            python_version: None,
            python_required_version: manifest.python.clone(),
            ttsforge_version: None,
            ttsforge_required_version: manifest.ttsforge_version.clone(),
            readio_version: None,
            readio_min_version: manifest.readio_min_version.clone(),
            readio_compatible: false,
            ffmpeg_available: false,
            ffprobe_available: false,
            document_adapter_available: false,
            specialist_versions,
            runtime_bytes,
            free_bytes,
            message,
        }
    }
}

fn directory_bytes(path: &Path) -> Option<u64> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if metadata.file_type().is_symlink() {
        return Some(0);
    }
    if metadata.is_file() {
        return Some(metadata.len());
    }
    if !metadata.is_dir() {
        return Some(0);
    }

    let mut bytes = 0_u64;
    for entry in fs::read_dir(path).ok()? {
        let path = entry.ok()?.path();
        let metadata = fs::symlink_metadata(&path).ok()?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            bytes = bytes.saturating_add(directory_bytes(&path)?);
        } else if metadata.is_file() {
            bytes = bytes.saturating_add(metadata.len());
        }
    }
    Some(bytes)
}

fn available_bytes(path: &Path) -> Option<u64> {
    platform_available_bytes(path.ancestors().find(|candidate| candidate.is_dir())?)
}

#[cfg(unix)]
fn platform_available_bytes(path: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe { libc::statvfs(path.as_ptr(), stats.as_mut_ptr()) } != 0 {
        return None;
    }
    let stats = unsafe { stats.assume_init() };
    Some((stats.f_bavail as u64).saturating_mul(stats.f_frsize as u64))
}

#[cfg(windows)]
fn platform_available_bytes(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let path: Vec<_> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut available = 0_u64;
    let result = unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (result != 0).then_some(available)
}

#[cfg(not(any(unix, windows)))]
fn platform_available_bytes(_path: &Path) -> Option<u64> {
    None
}
pub fn runtime_root(app: &AppHandle) -> Result<PathBuf, String> {
    let root = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("Cannot resolve application data directory: {error}"))?
        .join("runtime");
    Ok(root)
}

pub fn server_state_root(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|error| format!("Cannot resolve application data directory: {error}"))?
        .join("server"))
}

pub(crate) fn open_runtime_log(app: &AppHandle) -> Result<SharedLog, String> {
    let app_data = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("Cannot resolve application data directory: {error}"))?;
    let path = logging::runtime_log_path(&app_data);
    let log = logging::RotatingLog::open(path)
        .map_err(|error| format!("Cannot open runtime diagnostic log: {error}"))?;
    Ok(Arc::new(Mutex::new(log)))
}

fn venv_python_for_platform(root: &Path, windows: bool) -> PathBuf {
    if windows {
        root.join("venv").join("Scripts").join("python.exe")
    } else {
        root.join("venv").join("bin").join("python")
    }
}

pub fn venv_python(root: &Path) -> PathBuf {
    venv_python_for_platform(root, cfg!(target_os = "windows"))
}
fn media_tool_installed(root: &Path, name: &str) -> bool {
    let extension = if cfg!(windows) { ".exe" } else { "" };
    root.join("tools")
        .join(format!("{name}{extension}"))
        .is_file()
}

#[cfg(test)]
fn media_tools_installed(root: &Path) -> bool {
    media_tool_installed(root, "ffmpeg") && media_tool_installed(root, "ffprobe")
}

const RUNTIME_PROBE_SCRIPT: &str = r#"
import importlib.metadata as metadata
import importlib.util
import json
import sys

names = ["ttsforge", "readio", "ssmdconvert", "ssmd", "utterplan", "voicerender", "audiocompose", "audioexport"]
packages = {}
for name in names:
    try:
        packages[name] = metadata.version(name)
    except metadata.PackageNotFoundError:
        packages[name] = None
print(json.dumps({
    "python_version": ".".join(map(str, sys.version_info[:3])),
    "packages": packages,
    "document_adapter_available": importlib.util.find_spec("ssmdconvert") is not None,
}))
"#;

fn runtime_probe(python: &Path) -> Option<RuntimeProbe> {
    let output = Command::new(python)
        .args(["-c", RUNTIME_PROBE_SCRIPT])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    serde_json::from_slice(&output.stdout).ok()
}

fn version_tuple(version: &str) -> Option<(u64, u64, u64)> {
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn is_readio_compatible(actual: Option<&str>, minimum: &str) -> bool {
    let Some(actual) = actual.and_then(version_tuple) else {
        return false;
    };
    let Some(minimum) = version_tuple(minimum) else {
        return false;
    };
    actual.0 == minimum.0 && actual.1 == minimum.1 && actual.2 >= minimum.2
}
pub fn status(app: &AppHandle) -> RuntimeStatus {
    let manifest = runtime_manifest();
    let root = match runtime_root(app) {
        Ok(value) => value,
        Err(error) => {
            return RuntimeStatus::incomplete(&manifest, None, None, None, error);
        }
    };

    let python = venv_python(&root);
    if !python.is_file() {
        return RuntimeStatus::incomplete(
            &manifest,
            Some(root.display().to_string()),
            directory_bytes(&root),
            available_bytes(&root),
            "Managed Python environment has not been installed.".into(),
        );
    }

    let probe = runtime_probe(&python);
    let package_version = |name: &str| {
        probe
            .as_ref()
            .and_then(|probe| probe.packages.get(name).cloned().flatten())
    };
    let python_version = probe.as_ref().map(|probe| probe.python_version.clone());
    let ttsforge_version = package_version("ttsforge");
    let readio_version = package_version("readio");
    let specialist_versions: BTreeMap<String, Option<String>> = SPECIALIST_PACKAGES
        .iter()
        .map(|name| ((*name).to_string(), package_version(name)))
        .collect();
    let python_matches = python_version.as_deref().is_some_and(|version| {
        version == manifest.python || version.starts_with(&format!("{}.", manifest.python))
    });
    let ttsforge_matches = ttsforge_version.as_deref() == Some(manifest.ttsforge_version.as_str());
    let readio_compatible =
        is_readio_compatible(readio_version.as_deref(), &manifest.readio_min_version);
    let ffmpeg_available = media_tool_installed(&root, "ffmpeg");
    let ffprobe_available = media_tool_installed(&root, "ffprobe");
    let document_adapter_available = probe
        .as_ref()
        .is_some_and(|probe| probe.document_adapter_available);
    let specialists_ready = SPECIALIST_PACKAGES.iter().all(|name| {
        probe.as_ref().is_some_and(|probe| {
            probe
                .packages
                .get(*name)
                .is_some_and(|version| version.is_some())
        })
    });
    let installed = python_matches
        && ttsforge_matches
        && readio_compatible
        && ffmpeg_available
        && ffprobe_available
        && document_adapter_available
        && specialists_ready;

    let message = if installed {
        "Managed TTSForge desktop runtime is installed.".into()
    } else if !python_matches {
        format!(
            "Managed Python does not match required version {}. Repair the runtime.",
            manifest.python
        )
    } else if !ttsforge_matches {
        if let Some(version) = ttsforge_version.as_deref() {
            format!(
                "TTSForge {version} is installed, but {} is required.",
                manifest.ttsforge_version
            )
        } else {
            "Managed Python exists, but TTSForge is not installed.".into()
        }
    } else if !readio_compatible {
        match readio_version.as_deref() {
            Some(version) => format!(
                "Readio {version} is incompatible; required version is {} or newer in the same minor series.",
                manifest.readio_min_version
            ),
            None => "Readio is not installed in the managed runtime.".into(),
        }
    } else if !ffmpeg_available {
        "Managed runtime is incomplete because FFmpeg is missing. Repair the runtime.".into()
    } else if !ffprobe_available {
        "Managed runtime is incomplete because FFprobe is missing. Repair the runtime.".into()
    } else if !document_adapter_available {
        "Managed runtime is missing the SSMDConvert document adapter. Repair the runtime.".into()
    } else if !specialists_ready {
        let missing = SPECIALIST_PACKAGES
            .iter()
            .filter(|name| {
                !probe.as_ref().is_some_and(|probe| {
                    probe
                        .packages
                        .get(**name)
                        .is_some_and(|version| version.is_some())
                })
            })
            .copied()
            .collect::<Vec<_>>()
            .join(", ");
        format!("Managed runtime is missing specialist packages: {missing}. Repair the runtime.")
    } else {
        "Managed runtime is incomplete. Repair the runtime.".into()
    };

    RuntimeStatus {
        installed,
        runtime_dir: Some(root.display().to_string()),
        python_version,
        python_required_version: manifest.python,
        ttsforge_version,
        ttsforge_required_version: manifest.ttsforge_version,
        readio_version,
        readio_min_version: manifest.readio_min_version,
        readio_compatible,
        ffmpeg_available,
        ffprobe_available,
        document_adapter_available,
        specialist_versions,
        runtime_bytes: directory_bytes(&root),
        free_bytes: available_bytes(&root),
        message,
    }
}

pub fn backend_path(root: &Path) -> Result<OsString, String> {
    let mut paths = vec![root.join("tools")];
    if let Some(path) = env::var_os("PATH") {
        paths.extend(env::split_paths(&path));
    }
    env::join_paths(paths).map_err(|error| format!("Cannot construct backend PATH: {error}"))
}

pub fn remove(app: &AppHandle) -> Result<RuntimeStatus, String> {
    let root = runtime_root(app)?;
    if root.exists() {
        fs::remove_dir_all(&root).map_err(|error| {
            format!("Cannot remove managed runtime {}: {error}", root.display())
        })?;
    }
    Ok(status(app))
}

pub async fn run_uv(
    app: &AppHandle,
    root: &Path,
    stage: &str,
    args: Vec<String>,
    log: &SharedLog,
) -> Result<(), String> {
    logging::write_event(log, stage, "started", "command=uv")?;
    let command = app.shell().sidecar("uv").map_err(|error| {
        let message = format!(
            "Bundled uv sidecar is unavailable: {error}. Run scripts/fetch-uv.py before building."
        );
        let _ = logging::write_event(log, stage, "failure", &message);
        message
    })?;
    let python_dir = root.join("python");
    let cache_dir = root.join("uv-cache");
    let output = match command
        .args(args)
        .env("UV_PYTHON_INSTALL_DIR", python_dir.as_os_str())
        .env("UV_CACHE_DIR", cache_dir.as_os_str())
        .env("UV_PYTHON_PREFERENCE", "only-managed")
        .env("UV_PYTHON_DOWNLOADS", "manual")
        .output()
        .await
    {
        Ok(output) => output,
        Err(error) => {
            let message = format!("Failed to execute uv: {error}");
            let _ = logging::write_event(log, stage, "failure", &message);
            return Err(message);
        }
    };
    logging::write_process_output(log, stage, "stdout", &output.stdout)?;
    logging::write_process_output(log, stage, "stderr", &output.stderr)?;
    let exit_status = output
        .status
        .code()
        .map_or_else(|| "terminated".to_string(), |code| code.to_string());
    if !output.status.success() {
        logging::write_event(log, stage, "failure", &format!("exit_status={exit_status}"))?;
        let stderr = logging::bounded_output(&output.stderr);
        return Err(format!("uv failed: {}", stderr.trim()));
    }
    logging::write_event(log, stage, "success", &format!("exit_status={exit_status}"))?;
    Ok(())
}

const STATIC_FFMPEG_FETCH_SCRIPT: &str =
    "from static_ffmpeg import run; import json; print(json.dumps(run.get_or_fetch_platform_executables_else_raise()))";

fn install_media_tools(root: &Path, python: &Path, log: &SharedLog) -> Result<(), String> {
    logging::write_event(log, "ffmpeg_fetch", "started", "command=static_ffmpeg")?;
    let output = match Command::new(python)
        .args(["-c", STATIC_FFMPEG_FETCH_SCRIPT])
        .output()
    {
        Ok(output) => output,
        Err(error) => {
            let message = format!("Cannot provision FFmpeg and FFprobe: {error}");
            let _ = logging::write_event(log, "ffmpeg_fetch", "failure", &message);
            return Err(message);
        }
    };
    logging::write_process_output(log, "ffmpeg_fetch", "stdout", &output.stdout)?;
    logging::write_process_output(log, "ffmpeg_fetch", "stderr", &output.stderr)?;
    let exit_status = output
        .status
        .code()
        .map_or_else(|| "terminated".to_string(), |code| code.to_string());
    if !output.status.success() {
        logging::write_event(
            log,
            "ffmpeg_fetch",
            "failure",
            &format!("exit_status={exit_status}"),
        )?;
        return Err(format!(
            "FFmpeg provisioning failed: {}",
            logging::bounded_output(&output.stderr).trim()
        ));
    }
    logging::write_event(
        log,
        "ffmpeg_fetch",
        "success",
        &format!("exit_status={exit_status}"),
    )?;

    logging::write_event(
        log,
        "ffmpeg_path_parse",
        "started",
        "parsing executable paths",
    )?;
    let paths: Vec<PathBuf> = match String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| serde_json::from_str(line).ok())
    {
        Some(paths) => paths,
        None => {
            logging::write_event(
                log,
                "ffmpeg_path_parse",
                "failure",
                "no_executable_paths_returned",
            )?;
            return Err("FFmpeg provisioning returned no executable paths.".into());
        }
    };
    if paths.len() != 2 {
        logging::write_event(
            log,
            "ffmpeg_path_parse",
            "failure",
            &format!("returned_paths={}", paths.len()),
        )?;
        return Err("FFmpeg provisioning did not return both executables.".into());
    }
    logging::write_event(
        log,
        "ffmpeg_path_parse",
        "success",
        "returned_executable_paths=2",
    )?;

    logging::write_event(log, "ffmpeg_copy", "started", "copying managed executables")?;
    match copy_media_tools(root, &paths) {
        Ok(()) => logging::write_event(log, "ffmpeg_copy", "success", "copied_and_verified=2")?,
        Err(error) => {
            logging::write_event(log, "ffmpeg_copy", "failure", &error)?;
            return Err(error);
        }
    }
    Ok(())
}

fn copy_media_tools(root: &Path, paths: &[PathBuf]) -> Result<(), String> {
    let tools = root.join("tools");
    fs::create_dir_all(&tools)
        .map_err(|error| format!("Cannot create managed tools directory: {error}"))?;
    let extension = if cfg!(windows) { ".exe" } else { "" };
    for (source, name) in paths.iter().zip(["ffmpeg", "ffprobe"]) {
        if !source.is_file() {
            return Err(format!(
                "Provisioned executable is missing: {}",
                source.display()
            ));
        }
        let target = tools.join(format!("{name}{extension}"));
        fs::copy(source, &target)
            .map_err(|error| format!("Cannot install {}: {error}", target.display()))?;
    }
    Ok(())
}

pub async fn install(app: &AppHandle) -> Result<RuntimeStatus, String> {
    let manifest = runtime_manifest();
    let root = runtime_root(app)?;
    let log = open_runtime_log(app)?;
    logging::write_event(
        &log,
        "runtime_root_creation",
        "started",
        &format!("runtime_dir={}", root.display()),
    )?;
    if let Err(error) = fs::create_dir_all(&root) {
        let message = format!(
            "Cannot create runtime directory {}: {error}",
            root.display()
        );
        logging::write_event(&log, "runtime_root_creation", "failure", &message)?;
        return Err(message);
    }
    logging::write_event(
        &log,
        "runtime_root_creation",
        "success",
        "directory_ready=true",
    )?;

    run_uv(
        app,
        &root,
        "uv_python_install",
        vec!["python".into(), "install".into(), manifest.python.clone()],
        &log,
    )
    .await?;

    let venv = root.join("venv");
    run_uv(
        app,
        &root,
        "uv_venv",
        vec![
            "venv".into(),
            venv.display().to_string(),
            "--python".into(),
            manifest.python.clone(),
        ],
        &log,
    )
    .await?;

    let python = venv_python(&root);
    run_uv(
        app,
        &root,
        "uv_ttsforge_install",
        vec![
            "pip".into(),
            "install".into(),
            "--python".into(),
            python.display().to_string(),
            manifest.ttsforge_requirement(),
        ],
        &log,
    )
    .await?;

    run_uv(
        app,
        &root,
        "uv_static_ffmpeg_install",
        vec![
            "pip".into(),
            "install".into(),
            "--python".into(),
            python.display().to_string(),
            format!("static-ffmpeg=={}", manifest.static_ffmpeg_version),
        ],
        &log,
    )
    .await?;
    install_media_tools(&root, &python, &log)?;

    logging::write_event(
        &log,
        "runtime_verification",
        "started",
        "checking managed runtime",
    )?;
    let result = status(app);
    if !result.installed {
        logging::write_event(&log, "runtime_verification", "failure", &result.message)?;
        return Err("Runtime provisioning finished, but TTSForge could not be verified.".into());
    }
    logging::write_event(
        &log,
        "runtime_verification",
        "success",
        &format!(
            "ffmpeg_available={} ffprobe_available={}",
            result.ffmpeg_available, result.ffprobe_available
        ),
    )?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::{
        available_bytes, copy_media_tools, directory_bytes, is_readio_compatible,
        media_tools_installed, runtime_manifest, venv_python_for_platform, RuntimeStatus,
        RUNTIME_PROBE_SCRIPT, SPECIALIST_PACKAGES, STATIC_FFMPEG_FETCH_SCRIPT,
    };
    use std::fs;
    use std::path::Path;

    #[test]
    fn venv_python_paths_cover_windows_and_unix_layouts() {
        let root = Path::new("managed-runtime");
        assert_eq!(
            venv_python_for_platform(root, true),
            root.join("venv").join("Scripts").join("python.exe")
        );
        assert_eq!(
            venv_python_for_platform(root, false),
            root.join("venv").join("bin").join("python")
        );
    }

    #[test]
    fn managed_requirement_comes_from_runtime_manifest() {
        let manifest = runtime_manifest();
        assert_eq!(manifest.schema, 3);
        assert_eq!(manifest.python, "3.13");
        assert_eq!(manifest.ttsforge_requirement(), "ttsforge[desktop]==0.5.3");
        assert_eq!(manifest.readio_min_version, "0.6.9");
        assert_eq!(manifest.api_version, 1);
        assert_eq!(manifest.static_ffmpeg_version, "3.0");
        assert_eq!(
            SPECIALIST_PACKAGES,
            &[
                "ssmdconvert",
                "ssmd",
                "utterplan",
                "voicerender",
                "audiocompose",
                "audioexport"
            ]
        );
    }

    #[test]
    fn readio_version_must_match_supported_minor_and_minimum_patch() {
        assert!(is_readio_compatible(Some("0.6.9"), "0.6.9"));
        assert!(is_readio_compatible(Some("0.6.12"), "0.6.9"));
        assert!(!is_readio_compatible(Some("0.6.8"), "0.6.9"));
        assert!(!is_readio_compatible(Some("0.7.0"), "0.6.9"));
        assert!(!is_readio_compatible(None, "0.6.9"));
    }

    #[test]
    fn runtime_probe_reports_document_adapter_and_specialist_distributions() {
        assert!(RUNTIME_PROBE_SCRIPT.contains("find_spec(\"ssmdconvert\")"));
        for package in SPECIALIST_PACKAGES {
            assert!(RUNTIME_PROBE_SCRIPT.contains(package));
        }
    }

    #[test]
    fn incomplete_status_retains_required_versions_and_empty_specialist_facts() {
        let manifest = runtime_manifest();
        let status = RuntimeStatus::incomplete(&manifest, None, None, None, "Not installed".into());
        assert_eq!(status.python_required_version, "3.13");
        assert_eq!(status.ttsforge_required_version, "0.5.3");
        assert_eq!(status.readio_min_version, "0.6.9");
        assert!(!status.installed);
        assert!(!status.document_adapter_available);
        assert_eq!(status.specialist_versions.len(), SPECIALIST_PACKAGES.len());
        assert!(status.specialist_versions.values().all(Option::is_none));
    }

    #[test]
    fn runtime_storage_counts_regular_files_and_reports_free_space() {
        let base =
            std::env::temp_dir().join(format!("ttsforge-runtime-size-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let nested = base.join("nested");
        fs::create_dir_all(&nested).unwrap();
        fs::write(base.join("one.bin"), b"1234").unwrap();
        fs::write(nested.join("two.bin"), b"xyz").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(base.join("one.bin"), nested.join("linked.bin")).unwrap();

        assert_eq!(directory_bytes(&base), Some(7));
        assert!(available_bytes(&base).is_some());
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn managed_media_tools_require_ffmpeg_and_ffprobe() {
        let base =
            std::env::temp_dir().join(format!("ttsforge-media-tools-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let tools = base.join("tools");
        fs::create_dir_all(&tools).unwrap();

        let extension = if cfg!(windows) { ".exe" } else { "" };

        assert!(!media_tools_installed(&base));

        fs::write(tools.join(format!("ffmpeg{extension}")), b"ffmpeg").unwrap();
        assert!(!media_tools_installed(&base));

        fs::write(tools.join(format!("ffprobe{extension}")), b"ffprobe").unwrap();
        assert!(media_tools_installed(&base));

        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn static_ffmpeg_fetch_script_uses_pinned_v3_api() {
        assert!(STATIC_FFMPEG_FETCH_SCRIPT.contains("get_or_fetch_platform_executables_else_raise"));
    }

    #[test]
    fn copies_media_tools_to_managed_tools_directory() {
        let base = std::env::temp_dir().join(format!("ttsforge-tools-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let ffmpeg = base.join("source-ffmpeg");
        let ffprobe = base.join("source-ffprobe");
        fs::write(&ffmpeg, b"ffmpeg").unwrap();
        fs::write(&ffprobe, b"ffprobe").unwrap();
        let root = base.join("runtime");

        copy_media_tools(&root, &[ffmpeg, ffprobe]).unwrap();

        assert!(media_tools_installed(&root));
        let extension = if cfg!(windows) { ".exe" } else { "" };
        assert_eq!(
            fs::read(root.join("tools").join(format!("ffmpeg{extension}"))).unwrap(),
            b"ffmpeg"
        );
        assert_eq!(
            fs::read(root.join("tools").join(format!("ffprobe{extension}"))).unwrap(),
            b"ffprobe"
        );
        fs::remove_dir_all(base).unwrap();
    }
}
