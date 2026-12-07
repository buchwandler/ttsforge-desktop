use crate::logging::{self, SharedLog};
use crate::runtime;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;

const ENSURE_SCRIPT: &str = r#"
import json
import sys
from dataclasses import asdict
from readio.spacy_resources import ensure_spacy_model

print(json.dumps(asdict(ensure_spacy_model(sys.argv[1], sys.argv[2]))))
"#;

const VERIFY_SCRIPT: &str = r#"
import json
import sys
from dataclasses import asdict
from readio.spacy_resources import inspect_spacy_model

model = inspect_spacy_model(sys.argv[1], sys.argv[2])
if not model.installed:
    raise RuntimeError(f"spaCy model {model.model!r} is not installed")
print(json.dumps(asdict(model)))
"#;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct SpacyModel {
    pub language: String,
    pub tier: String,
    pub model: String,
    pub installed: bool,
    pub spacy_version: Option<String>,
    pub model_version: Option<String>,
}

pub(crate) fn validate_request(language: &str, tier: &str) -> Result<(), String> {
    if language.is_empty()
        || language.len() > 35
        || !language
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err("The spaCy model language is invalid.".into());
    }
    if !matches!(tier, "sm" | "md" | "lg" | "trf") {
        return Err("The spaCy model tier must be sm, md, lg, or trf.".into());
    }
    Ok(())
}

pub(crate) fn install_and_verify(
    root: &Path,
    language: &str,
    tier: &str,
    log: &SharedLog,
) -> Result<SpacyModel, String> {
    validate_request(language, tier)?;
    let details = format!("language={language} tier={tier}");

    let python = runtime::venv_python(root);
    let path = runtime::backend_path(root)?;

    let installed = run_stage(
        &python,
        &path,
        "spacy_model_install",
        ENSURE_SCRIPT,
        language,
        tier,
        log,
    );
    let installed = match installed {
        Ok(model) => model,
        Err(error) => {
            let _ = logging::write_event(log, "spacy_model_install_failure", "failure", &details);
            return Err(error);
        }
    };
    let details = format!("language={language} tier={tier} model={}", installed.model);
    let verified = run_stage(
        &python,
        &path,
        "spacy_model_verify",
        VERIFY_SCRIPT,
        language,
        tier,
        log,
    );
    let verified = match verified {
        Ok(model) => model,
        Err(error) => {
            let _ = logging::write_event(log, "spacy_model_install_failure", "failure", &details);
            return Err(error);
        }
    };
    if installed.model != verified.model {
        let error = "The spaCy model changed between installation and fresh-process verification.";
        let _ = logging::write_event(log, "spacy_model_install_failure", "failure", &details);
        return Err(error.into());
    }

    Ok(verified)
}

fn run_stage(
    python: &Path,
    path: &std::ffi::OsStr,
    stage: &str,
    script: &str,
    language: &str,
    tier: &str,
    log: &SharedLog,
) -> Result<SpacyModel, String> {
    let details = format!("language={language} tier={tier}");
    logging::write_event(log, stage, "started", &details)?;
    let output = match Command::new(python)
        .args(["-c", script, language, tier])
        .env("PATH", path)
        .output()
    {
        Ok(output) => output,
        Err(error) => {
            let message = format!("Cannot run spaCy {stage} process: {error}");
            let _ = logging::write_event(log, stage, "failure", &message);
            return Err(message);
        }
    };
    logging::write_process_output(log, stage, "stdout", &output.stdout)?;
    logging::write_process_output(log, stage, "stderr", &output.stderr)?;
    if !output.status.success() {
        let exit_status = output
            .status
            .code()
            .map_or_else(|| "terminated".to_string(), |code| code.to_string());
        let diagnostic = if output.stderr.is_empty() {
            logging::bounded_output(&output.stdout)
        } else {
            logging::bounded_output(&output.stderr)
        };
        let message = format!(
            "spaCy {stage} process failed (exit {exit_status}): {}",
            diagnostic.trim()
        );
        let _ = logging::write_event(
            log,
            stage,
            "failure",
            &format!("{details} exit_status={exit_status}"),
        );
        return Err(message);
    }
    let model = match parse_model_output(&output.stdout).and_then(|model| {
        validate_model(&model, language, tier)?;
        Ok(model)
    }) {
        Ok(model) => model,
        Err(error) => {
            let _ = logging::write_event(log, stage, "failure", &format!("{details} {error}"));
            return Err(error);
        }
    };
    let details = format!("{details} model={}", model.model);
    logging::write_event(log, stage, "success", &details)?;
    Ok(model)
}

fn parse_model_output(stdout: &[u8]) -> Result<SpacyModel, String> {
    let output = String::from_utf8_lossy(stdout);
    let line = output
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .ok_or_else(|| "spaCy process returned no model information.".to_string())?;
    serde_json::from_str(line.trim())
        .map_err(|error| format!("spaCy process returned invalid model information: {error}"))
}

fn validate_model(model: &SpacyModel, language: &str, tier: &str) -> Result<(), String> {
    if model.language != language || model.tier != tier {
        return Err("spaCy process returned information for a different language or tier.".into());
    }
    if !model.installed {
        return Err(format!(
            "spaCy model {} is not installed after verification.",
            model.model
        ));
    }
    Ok(())
}

pub(crate) fn finish_mutation<T>(
    operation: Result<T, String>,
    restart: impl FnOnce() -> Result<bool, String>,
) -> Result<(T, bool), String> {
    let restart = restart();
    match (operation, restart) {
        (Ok(value), Ok(restarted)) => Ok((value, restarted)),
        (Err(error), Ok(_)) => Err(error),
        (Ok(_), Err(error)) => Err(format!(
            "spaCy model provisioning succeeded, but backend restart failed: {error}"
        )),
        (Err(error), Err(restart_error)) => Err(format!(
            "{error}; backend restart also failed: {restart_error}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        finish_mutation, parse_model_output, validate_model, validate_request, SpacyModel,
    };

    #[test]
    fn validates_trusted_language_and_supported_tier() {
        assert!(validate_request("pt-BR", "lg").is_ok());
        assert!(validate_request("", "sm").is_err());
        assert!(validate_request("en-US\nsecret", "sm").is_err());
        assert!(validate_request("en-US", "latest").is_err());
    }

    #[test]
    fn parses_and_validates_fresh_process_model_information() {
        let model = parse_model_output(
            br#"{"language":"en-US","tier":"lg","model":"en_core_web_lg","installed":true,"spacy_version":"3.8.0","model_version":"3.8.0"}"#,
        )
        .unwrap();
        validate_model(&model, "en-US", "lg").unwrap();
        assert_eq!(model.model, "en_core_web_lg");
        assert!(validate_model(&model, "en-US", "md").is_err());
        assert!(parse_model_output(b"not json").is_err());
    }

    #[test]
    fn installer_failure_still_restarts_a_previously_running_backend() {
        let restart_called = std::cell::Cell::new(false);
        let operation: Result<SpacyModel, String> = Err("installer failed".into());
        let result = finish_mutation(operation, || {
            restart_called.set(true);
            Ok(true)
        });
        assert_eq!(result, Err("installer failed".into()));
        assert!(restart_called.get());
    }

    #[test]
    fn reports_restart_failure_after_successful_or_failed_installation() {
        let success = finish_mutation(Ok("installed"), || Err("backend unavailable".into()));
        assert_eq!(
            success,
            Err(
                "spaCy model provisioning succeeded, but backend restart failed: backend unavailable"
                    .into()
            )
        );
        let failure = finish_mutation::<()>(Err("installer failed".into()), || {
            Err("backend unavailable".into())
        });
        assert_eq!(
            failure,
            Err("installer failed; backend restart also failed: backend unavailable".into())
        );
    }
}
