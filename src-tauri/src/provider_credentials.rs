use keyring::{Entry, Error as KeyringError};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use tauri::{AppHandle, Manager};
use url::Url;

const SERVICE: &str = "ttsforge-desktop";
const ACCOUNT: &str = "provider:mimo:active";
const PAYG_URL: &str = "https://api.xiaomimimo.com/v1";

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CredentialKind {
    PayAsYouGo,
    TokenPlan,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MimoCredentialInput {
    pub credential_kind: CredentialKind,
    pub api_key: String,
    pub base_url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MimoCredentialStatus {
    configured: bool,
    credential_kind: Option<CredentialKind>,
    base_url: Option<String>,
    key_hint: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MimoMetadata {
    credential_kind: CredentialKind,
    base_url: String,
    configured: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProviderFile {
    schema: u32,
    mimo: Option<MimoMetadata>,
}

impl Default for ProviderFile {
    fn default() -> Self {
        Self {
            schema: 1,
            mimo: None,
        }
    }
}

pub(crate) struct ValidatedCredential {
    metadata: MimoMetadata,
    api_key: String,
}

pub(crate) struct BackendCredentials {
    api_key: String,
    base_url: String,
}

pub(crate) trait SecretStore {
    fn set(&self, secret: &str) -> Result<(), String>;
    fn get(&self) -> Result<Option<String>, String>;
    fn delete(&self) -> Result<(), String>;
}

struct OsSecretStore;

impl OsSecretStore {
    fn entry() -> Result<Entry, String> {
        Entry::new(SERVICE, ACCOUNT)
            .map_err(|error| format!("Cannot access the OS credential vault: {error}"))
    }
}

impl SecretStore for OsSecretStore {
    fn set(&self, secret: &str) -> Result<(), String> {
        Self::entry()?
            .set_password(secret)
            .map_err(|error| format!("Cannot save the Mimo credential in the OS vault: {error}"))
    }

    fn get(&self) -> Result<Option<String>, String> {
        match Self::entry()?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(error) => Err(format!(
                "Cannot read the Mimo credential from the OS vault: {error}"
            )),
        }
    }

    fn delete(&self) -> Result<(), String> {
        match Self::entry()?.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(error) => Err(format!(
                "Cannot remove the Mimo credential from the OS vault: {error}"
            )),
        }
    }
}

struct ProviderCredentials<S: SecretStore> {
    config_path: PathBuf,
    secret_store: S,
}

impl<S: SecretStore> ProviderCredentials<S> {
    fn new(config_path: PathBuf, secret_store: S) -> Self {
        Self {
            config_path,
            secret_store,
        }
    }

    fn status(&self) -> Result<MimoCredentialStatus, String> {
        let file = load_provider_file(&self.config_path)?;
        let Some(metadata) = file.mimo else {
            return Ok(MimoCredentialStatus {
                configured: false,
                credential_kind: None,
                base_url: None,
                key_hint: None,
            });
        };
        let Some(api_key) = self.secret_store.get()? else {
            return Ok(MimoCredentialStatus {
                configured: false,
                credential_kind: None,
                base_url: None,
                key_hint: None,
            });
        };
        validate_pair(metadata.credential_kind, api_key, metadata.base_url.clone())?;
        Ok(MimoCredentialStatus {
            configured: true,
            credential_kind: Some(metadata.credential_kind),
            base_url: Some(metadata.base_url),
            key_hint: None,
        })
    }

    fn save(&self, credential: ValidatedCredential) -> Result<MimoCredentialStatus, String> {
        let mut file = load_provider_file(&self.config_path)?;
        let previous_secret = self.secret_store.get()?;
        self.secret_store.set(&credential.api_key)?;
        file.mimo = Some(credential.metadata);
        if let Err(error) = write_provider_file(&self.config_path, &file) {
            return Err(restore_secret(&self.secret_store, previous_secret, error));
        }
        self.status()
    }

    fn clear(&self) -> Result<MimoCredentialStatus, String> {
        let mut file = load_provider_file(&self.config_path)?;
        let previous_secret = self.secret_store.get()?;
        self.secret_store.delete()?;
        file.mimo = None;
        if let Err(error) = write_provider_file(&self.config_path, &file) {
            return Err(restore_secret(&self.secret_store, previous_secret, error));
        }
        self.status()
    }

    fn backend_credentials(&self) -> Result<Option<BackendCredentials>, String> {
        let file = load_provider_file(&self.config_path)?;
        let Some(metadata) = file.mimo else {
            return Ok(None);
        };
        let Some(api_key) = self.secret_store.get()? else {
            return Ok(None);
        };
        validate_pair(
            metadata.credential_kind,
            api_key.clone(),
            metadata.base_url.clone(),
        )?;
        Ok(Some(BackendCredentials {
            api_key,
            base_url: metadata.base_url,
        }))
    }
}

pub(crate) fn validate(input: MimoCredentialInput) -> Result<ValidatedCredential, String> {
    let (api_key, base_url) = match input.credential_kind {
        CredentialKind::PayAsYouGo => (input.api_key, PAYG_URL.to_string()),
        CredentialKind::TokenPlan => {
            let base_url = input
                .base_url
                .ok_or_else(|| "A Token Plan endpoint is required.".to_string())?;
            (input.api_key, base_url)
        }
    };
    validate_pair(input.credential_kind, api_key, base_url)
}

fn validate_pair(
    credential_kind: CredentialKind,
    api_key: String,
    base_url: String,
) -> Result<ValidatedCredential, String> {
    if api_key.trim() != api_key || api_key.bytes().any(|byte| byte.is_ascii_control()) {
        return Err(
            "The Mimo API key must not contain surrounding whitespace or control characters."
                .into(),
        );
    }
    let payg_key = api_key
        .strip_prefix("sk-")
        .is_some_and(|suffix| !suffix.is_empty());
    let token_plan_key = ["tp-", "ttp-"].iter().any(|prefix| {
        api_key
            .strip_prefix(prefix)
            .is_some_and(|suffix| !suffix.is_empty())
    });
    let parsed_url = parse_https_url(&base_url)?;
    match credential_kind {
        CredentialKind::PayAsYouGo if payg_key && base_url == PAYG_URL => {}
        CredentialKind::PayAsYouGo => {
            return Err(
                "Pay-as-you-go credentials require an sk- key and the standard Mimo endpoint."
                    .into(),
            );
        }
        CredentialKind::TokenPlan
            if token_plan_key
                && parsed_url.host_str().is_some_and(|host| {
                    host.starts_with("token-plan-") && host.ends_with(".xiaomimimo.com")
                }) => {}
        CredentialKind::TokenPlan => {
            return Err("Token Plan requires a tp-/ttp- key and a Token Plan endpoint.".into());
        }
    }
    Ok(ValidatedCredential {
        metadata: MimoMetadata {
            credential_kind,
            base_url,
            configured: true,
        },
        api_key,
    })
}

fn parse_https_url(value: &str) -> Result<Url, String> {
    let parsed = Url::parse(value)
        .map_err(|_| "The Mimo endpoint must be a valid HTTPS URL.".to_string())?;
    if parsed.scheme() != "https"
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(
            "The Mimo endpoint must be a credential-free HTTPS URL without query or fragment."
                .into(),
        );
    }
    Ok(parsed)
}

fn load_provider_file(path: &Path) -> Result<ProviderFile, String> {
    let contents = match fs::read(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(ProviderFile::default())
        }
        Err(error) => return Err(format!("Cannot read provider metadata: {error}")),
    };
    let file: ProviderFile = serde_json::from_slice(&contents)
        .map_err(|error| format!("Cannot parse provider metadata: {error}"))?;
    if file.schema != 1 {
        return Err("Unsupported provider metadata schema.".into());
    }
    if let Some(metadata) = &file.mimo {
        if !metadata.configured {
            return Err("Provider metadata is not marked configured.".into());
        }
        let parsed = parse_https_url(&metadata.base_url)?;
        if metadata.credential_kind == CredentialKind::PayAsYouGo && metadata.base_url != PAYG_URL {
            return Err("Invalid pay-as-you-go provider metadata.".into());
        }
        if metadata.credential_kind == CredentialKind::TokenPlan
            && !parsed.host_str().is_some_and(|host| {
                host.starts_with("token-plan-") && host.ends_with(".xiaomimimo.com")
            })
        {
            return Err("Invalid Token Plan provider metadata.".into());
        }
    }
    Ok(file)
}

fn write_provider_file(path: &Path, file: &ProviderFile) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "Provider metadata has no parent directory.".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Cannot create provider metadata directory: {error}"))?;
    let temporary = parent.join(format!(".providers.{}.tmp", uuid::Uuid::new_v4()));
    let contents = serde_json::to_vec_pretty(file)
        .map_err(|error| format!("Cannot serialize provider metadata: {error}"))?;
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| format!("Cannot create temporary provider metadata: {error}"))?;
    if let Err(error) = output.write_all(&contents).and_then(|()| output.sync_all()) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("Cannot write provider metadata: {error}"));
    }
    drop(output);
    replace_file(&temporary, path)
}

#[cfg(not(windows))]
fn replace_file(temporary: &Path, destination: &Path) -> Result<(), String> {
    fs::rename(temporary, destination)
        .map_err(|error| format!("Cannot save provider metadata: {error}"))
}

#[cfg(windows)]
fn replace_file(temporary: &Path, destination: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    let source: Vec<u16> = temporary.as_os_str().encode_wide().chain(Some(0)).collect();
    let target: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let result = unsafe {
        MoveFileExW(
            source.as_ptr(),
            target.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if result == 0 {
        let error = std::io::Error::last_os_error();
        let _ = fs::remove_file(temporary);
        return Err(format!("Cannot save provider metadata: {error}"));
    }
    Ok(())
}

fn restore_secret<S: SecretStore>(store: &S, previous: Option<String>, original: String) -> String {
    let rollback = match previous {
        Some(secret) => store.set(&secret),
        None => store.delete(),
    };
    match rollback {
        Ok(()) => original,
        Err(error) => format!("{original}; credential rollback failed: {error}"),
    }
}

fn provider_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|directory| directory.join("providers.json"))
        .map_err(|error| format!("Cannot locate provider metadata: {error}"))
}

pub(crate) fn status(app: &AppHandle) -> Result<MimoCredentialStatus, String> {
    ProviderCredentials::new(provider_path(app)?, OsSecretStore).status()
}

pub(crate) fn save(
    app: &AppHandle,
    credential: ValidatedCredential,
) -> Result<MimoCredentialStatus, String> {
    ProviderCredentials::new(provider_path(app)?, OsSecretStore).save(credential)
}

pub(crate) fn clear(app: &AppHandle) -> Result<MimoCredentialStatus, String> {
    ProviderCredentials::new(provider_path(app)?, OsSecretStore).clear()
}

pub(crate) fn backend_credentials(app: &AppHandle) -> Result<Option<BackendCredentials>, String> {
    ProviderCredentials::new(provider_path(app)?, OsSecretStore).backend_credentials()
}

pub(crate) fn apply_backend_environment(
    command: &mut Command,
    credentials: Option<BackendCredentials>,
) -> Option<Arc<str>> {
    command
        .env_remove("MIMO_API_KEY")
        .env_remove("MIMO_BASE_URL")
        .env_remove("MIMO_PROFILE")
        .env_remove("MIMOSYNTH_CONFIG");
    let Some(credentials) = credentials else {
        return None;
    };
    let api_key: Arc<str> = credentials.api_key.into();
    command
        .env("MIMO_API_KEY", api_key.as_ref())
        .env("MIMO_BASE_URL", credentials.base_url);
    Some(api_key)
}

pub(crate) fn mutate_and_restart<T>(
    stop: impl FnOnce() -> Result<bool, String>,
    mutation: impl FnOnce() -> Result<T, String>,
    restart: impl FnOnce() -> Result<(), String>,
) -> Result<(T, bool), String> {
    let was_running = stop()?;
    let operation = mutation();
    let restart_result = if was_running { restart() } else { Ok(()) };
    match (operation, restart_result) {
        (Ok(value), Ok(())) => Ok((value, was_running)),
        (Err(error), Ok(())) => Err(error),
        (Ok(_), Err(error)) => Err(format!(
            "Credential change completed, but backend restart failed: {error}"
        )),
        (Err(error), Err(restart)) => {
            Err(format!("{error}; backend restart also failed: {restart}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        apply_backend_environment, validate, CredentialKind, MimoCredentialInput,
        ProviderCredentials, SecretStore, PAYG_URL,
    };
    use std::cell::Cell;
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MemoryStore(Mutex<Option<String>>);

    impl SecretStore for MemoryStore {
        fn set(&self, secret: &str) -> Result<(), String> {
            *self.0.lock().unwrap() = Some(secret.to_string());
            Ok(())
        }

        fn get(&self) -> Result<Option<String>, String> {
            Ok(self.0.lock().unwrap().clone())
        }

        fn delete(&self) -> Result<(), String> {
            *self.0.lock().unwrap() = None;
            Ok(())
        }
    }

    fn temp_path() -> PathBuf {
        std::env::temp_dir().join(format!("ttsforge-providers-{}.json", uuid::Uuid::new_v4()))
    }

    fn payg_input(api_key: &str) -> MimoCredentialInput {
        MimoCredentialInput {
            credential_kind: CredentialKind::PayAsYouGo,
            api_key: api_key.into(),
            base_url: None,
        }
    }

    fn token_input(api_key: &str, base_url: &str) -> MimoCredentialInput {
        MimoCredentialInput {
            credential_kind: CredentialKind::TokenPlan,
            api_key: api_key.into(),
            base_url: Some(base_url.into()),
        }
    }

    #[test]
    fn validates_payg_and_token_plan_credentials_and_endpoint_pairs() {
        let payg = validate(payg_input("sk-live-key")).unwrap();
        assert_eq!(payg.metadata.base_url, PAYG_URL);
        assert_eq!(payg.api_key, "sk-live-key");
        for key in ["tp-individual", "ttp-team"] {
            let token =
                validate(token_input(key, "https://token-plan-ams.xiaomimimo.com/v1")).unwrap();
            assert_eq!(token.metadata.credential_kind, CredentialKind::TokenPlan);
        }
    }

    #[test]
    fn rejects_invalid_keys_endpoints_and_credential_mode_mismatches() {
        assert!(validate(payg_input("tp-token")).is_err());
        assert!(validate(payg_input("sk-")).is_err());
        assert!(validate(payg_input(" sk-key ")).is_err());
        assert!(validate(token_input(
            "sk-key",
            "https://token-plan-ams.xiaomimimo.com/v1"
        ))
        .is_err());
        assert!(validate(token_input("tp-key", "https://api.xiaomimimo.com/v1")).is_err());
        assert!(validate(token_input(
            "tp-key",
            "http://token-plan-ams.xiaomimimo.com/v1"
        ))
        .is_err());
        assert!(validate(token_input(
            "tp-key",
            "https://user:pass@token-plan-ams.xiaomimimo.com/v1"
        ))
        .is_err());
        assert!(validate(token_input(
            "tp-key",
            "https://token-plan-ams.xiaomimimo.com/v1?key=x"
        ))
        .is_err());
        assert!(validate(token_input("tp-key", "https://other.example/v1")).is_err());
        assert!(validate(MimoCredentialInput {
            credential_kind: CredentialKind::TokenPlan,
            api_key: "ttp-team".into(),
            base_url: None,
        })
        .is_err());
    }

    #[test]
    fn secret_stays_in_vault_and_never_appears_in_metadata_or_status() {
        let path = temp_path();
        let store = MemoryStore::default();
        let provider = ProviderCredentials::new(path.clone(), store);
        let secret = "sk-never-return-this";
        let status = provider
            .save(validate(payg_input(secret)).unwrap())
            .unwrap();
        assert!(status.configured);
        assert_eq!(status.credential_kind, Some(CredentialKind::PayAsYouGo));
        assert_eq!(status.key_hint, None);
        let status_json = serde_json::to_string(&status).unwrap();
        let metadata = fs::read_to_string(&path).unwrap();
        assert!(!status_json.contains(secret));
        assert!(!metadata.contains(secret));
        assert!(metadata.contains(PAYG_URL));
        assert!(metadata.contains("\"configured\": true"));
        assert_eq!(
            provider.backend_credentials().unwrap().unwrap().api_key,
            secret
        );
        let cleared = provider.clear().unwrap();
        assert!(!cleared.configured);
        assert!(provider.backend_credentials().unwrap().is_none());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn child_environment_receives_only_selected_credentials() {
        let mut command = Command::new("backend");
        command.env("MIMO_API_KEY", "inherited-key");
        command.env("MIMO_PROFILE", "payg");
        command.env("MIMOSYNTH_CONFIG", "/tmp/plaintext-mimo.toml");
        let absent_secret = apply_backend_environment(&mut command, None);
        assert!(absent_secret.is_none());
        let env = command.get_envs().collect::<Vec<_>>();
        assert!(env
            .iter()
            .any(|(key, value)| { *key == "MIMO_API_KEY" && value.is_none() }));
        assert!(env
            .iter()
            .any(|(key, value)| { *key == "MIMO_PROFILE" && value.is_none() }));
        assert!(env
            .iter()
            .any(|(key, value)| { *key == "MIMOSYNTH_CONFIG" && value.is_none() }));
        let credentials = super::validate(payg_input("sk-child-key")).unwrap();
        let backend_credentials = super::BackendCredentials {
            api_key: credentials.api_key,
            base_url: credentials.metadata.base_url,
        };
        let mimo_secret = apply_backend_environment(&mut command, Some(backend_credentials));
        assert_eq!(mimo_secret.as_deref(), Some("sk-child-key"));
        let env = command.get_envs().collect::<Vec<_>>();
        assert!(env.iter().any(|(key, value)| {
            *key == "MIMO_API_KEY" && value.is_some_and(|value| value == "sk-child-key")
        }));
        assert!(env.iter().any(|(key, value)| {
            *key == "MIMO_BASE_URL" && value.is_some_and(|value| value == PAYG_URL)
        }));
    }

    #[test]
    fn save_and_delete_follow_stopped_running_and_active_job_lifecycle() {
        for action in ["save", "delete"] {
            for running in [false, true] {
                let path = temp_path();
                let provider = ProviderCredentials::new(path.clone(), MemoryStore::default());
                if action == "delete" {
                    provider
                        .save(validate(payg_input("sk-before-delete")).unwrap())
                        .unwrap();
                }
                let restart_called = Cell::new(false);
                let result = super::mutate_and_restart(
                    || Ok(running),
                    || {
                        if action == "save" {
                            provider
                                .save(validate(payg_input("sk-after-save")).unwrap())
                                .map(|status| status.configured)
                        } else {
                            provider.clear().map(|status| status.configured)
                        }
                    },
                    || {
                        restart_called.set(true);
                        Ok(())
                    },
                )
                .unwrap();
                assert_eq!(result, (action == "save", running));
                assert_eq!(restart_called.get(), running);
                assert_eq!(provider.status().unwrap().configured, action == "save");
                let _ = fs::remove_file(path);
            }

            let path = temp_path();
            let provider = ProviderCredentials::new(path.clone(), MemoryStore::default());
            if action == "delete" {
                provider
                    .save(validate(payg_input("sk-before-delete")).unwrap())
                    .unwrap();
            }
            let was_configured = action == "delete";
            let mutation_called = Cell::new(false);
            let restart_called = Cell::new(false);
            let result = super::mutate_and_restart::<bool>(
                || Err("engine_change_blocked_active_job".into()),
                || {
                    mutation_called.set(true);
                    if action == "save" {
                        provider
                            .save(validate(payg_input("sk-after-save")).unwrap())
                            .map(|status| status.configured)
                    } else {
                        provider.clear().map(|status| status.configured)
                    }
                },
                || {
                    restart_called.set(true);
                    Ok(())
                },
            );
            assert!(result
                .unwrap_err()
                .contains("engine_change_blocked_active_job"));
            assert!(!mutation_called.get());
            assert!(!restart_called.get());
            assert_eq!(provider.status().unwrap().configured, was_configured);
            let _ = fs::remove_file(path);
        }
    }
    #[test]
    fn credential_change_reports_restart_failures_without_skipping_restart() {
        let restarted = Cell::new(false);
        let failed_save = super::mutate_and_restart::<()>(
            || Ok(true),
            || Err("vault write failed".into()),
            || {
                restarted.set(true);
                Ok(())
            },
        );
        assert_eq!(failed_save, Err("vault write failed".into()));
        assert!(restarted.get());

        let failed_restart = super::mutate_and_restart(
            || Ok(true),
            || Ok(()),
            || Err("backend failed to restart".into()),
        );
        assert!(failed_restart
            .unwrap_err()
            .contains("Credential change completed, but backend restart failed"));
    }
}
