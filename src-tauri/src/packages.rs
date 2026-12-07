use serde::Deserialize;
use std::collections::HashSet;

const REGISTRY_TEXT: &str = include_str!("../../runtime/python-package-registry.toml");

// These are the Desktop-supported dependency contracts, not frontend input.
const TRUSTED_REQUIREMENTS: &[(&str, &str, &str)] = &[
    ("readio", "readio[spacy,documents]>=0.6.9,<0.7", "framework"),
    ("voicerender", "voicerender>=0.2.13,<0.3", "specialist"),
    ("utterplan", "utterplan[spacy]>=0.6.19,<0.7", "specialist"),
    (
        "ssmdconvert",
        "ssmdconvert[pdf,docx]>=0.2.6,<0.3",
        "specialist",
    ),
    ("ssmd", "ssmd>=0.9.3,<0.10", "specialist"),
    ("audiocompose", "audiocompose>=0.3.12,<0.4", "specialist"),
    ("audioexport", "audioexport>=0.1.8,<0.2", "specialist"),
];

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegistryFile {
    schema: u32,
    package: Vec<ManagedPackage>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ManagedPackage {
    pub id: String,
    pub label: String,
    pub distribution: String,
    pub requirement: String,
    pub role: String,
    pub mutable: bool,
    pub removable: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct PackageRegistry {
    pub packages: Vec<ManagedPackage>,
}

impl PackageRegistry {
    fn parse(text: &str) -> Result<Self, String> {
        let file: RegistryFile = toml::from_str(text)
            .map_err(|error| format!("Invalid managed package registry: {error}"))?;
        if file.schema != 1 || file.package.is_empty() {
            return Err("Unsupported or empty managed package registry.".into());
        }
        let mut ids = HashSet::new();
        let mut distributions = HashSet::new();
        for package in &file.package {
            if !ids.insert(package.id.as_str())
                || !distributions.insert(package.distribution.as_str())
            {
                return Err(format!(
                    "Duplicate managed package ID or distribution: {}.",
                    package.id
                ));
            }
            let trusted = TRUSTED_REQUIREMENTS
                .iter()
                .find(|(id, _, _)| *id == package.id);
            let Some((id, requirement, role)) = trusted else {
                return Err(format!("Untrusted managed package ID {:?}.", package.id));
            };
            if package.distribution != *id
                || package.requirement != *requirement
                || package.role != *role
                || package.label.trim().is_empty()
                || !package.mutable
                || package.removable
            {
                return Err(format!(
                    "Invalid managed package contract for {:?}.",
                    package.id
                ));
            }
        }
        if ids.len() != TRUSTED_REQUIREMENTS.len() {
            return Err("The managed package registry is incomplete.".into());
        }
        Ok(Self {
            packages: file.package,
        })
    }

    pub(crate) fn bundled() -> Result<Self, String> {
        Self::parse(REGISTRY_TEXT)
    }

    pub(crate) fn get(&self, id: &str) -> Result<&ManagedPackage, String> {
        self.packages
            .iter()
            .find(|package| package.id == id)
            .ok_or_else(|| format!("Unsupported managed package ID {id:?}."))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PackageAction {
    Update,
    Repair,
}

pub(crate) fn mutation_args(
    python: &std::path::Path,
    registry: &PackageRegistry,
    id: Option<&str>,
    action: PackageAction,
    ttsforge_version: &str,
) -> Result<Vec<String>, String> {
    let selected: Vec<&ManagedPackage> = match id {
        Some(id) => vec![registry.get(id)?],
        None if action == PackageAction::Update => registry.packages.iter().collect(),
        None => return Err("Repair requires a managed package ID.".into()),
    };
    let mut args = vec![
        "pip".into(),
        "install".into(),
        "--python".into(),
        python.display().to_string(),
    ];
    for package in &selected {
        args.push(match action {
            PackageAction::Update => "--upgrade-package".into(),
            PackageAction::Repair => "--reinstall-package".into(),
        });
        args.push(package.distribution.clone());
    }
    args.push(format!("ttsforge[desktop]=={ttsforge_version}"));
    args.extend(
        selected
            .into_iter()
            .map(|package| package.requirement.clone()),
    );
    Ok(args)
}

const PROBE_SCRIPT: &str = r#"
import importlib.metadata as metadata
import json
import sys
from packaging.requirements import Requirement

result = []
for text in sys.argv[1:]:
    req = Requirement(text)
    try:
        version = metadata.version(req.name)
    except metadata.PackageNotFoundError:
        version = None
    result.append({"version": version, "compatible": version is not None and req.specifier.contains(version)})
print(json.dumps(result))
"#;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ManagedPackageStatus {
    pub id: String,
    pub label: String,
    pub distribution: String,
    pub supported_requirement: String,
    pub installed_version: Option<String>,
    pub state: String,
}

#[derive(Deserialize)]
struct PackageProbe {
    version: Option<String>,
    compatible: bool,
}

pub(crate) fn status(
    python: &std::path::Path,
    registry: &PackageRegistry,
) -> Result<Vec<ManagedPackageStatus>, String> {
    let mut command = std::process::Command::new(python);
    command.args(["-c", PROBE_SCRIPT]);
    command.args(registry.packages.iter().map(|package| &package.requirement));
    let output = command
        .output()
        .map_err(|error| format!("Cannot inspect managed packages: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Managed package inspection failed: {}",
            crate::logging::bounded_output(&output.stderr)
        ));
    }
    parse_status(&output.stdout, registry)
}

fn parse_status(
    output: &[u8],
    registry: &PackageRegistry,
) -> Result<Vec<ManagedPackageStatus>, String> {
    let probes: Vec<PackageProbe> = serde_json::from_slice(output)
        .map_err(|error| format!("Invalid managed package inspection output: {error}"))?;
    if probes.len() != registry.packages.len() {
        return Err("Managed package inspection returned an incomplete result.".into());
    }
    Ok(registry
        .packages
        .iter()
        .zip(probes)
        .map(|(package, probe)| {
            let state = if probe.version.is_none() {
                "missing"
            } else if probe.compatible {
                "ready"
            } else {
                "incompatible"
            };
            ManagedPackageStatus {
                id: package.id.clone(),
                label: package.label.clone(),
                distribution: package.distribution.clone(),
                supported_requirement: package.requirement.clone(),
                installed_version: probe.version,
                state: state.into(),
            }
        })
        .collect())
}

pub(crate) fn verify_runtime(python: &std::path::Path) -> Result<(), String> {
    let output = std::process::Command::new(python)
        .args(["-c", "import ttsforge.server.app, readio, voicerender, utterplan, ssmdconvert, ssmd, audiocompose, audioexport"])
        .output()
        .map_err(|error| format!("Cannot verify managed library imports: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Managed library import verification failed: {}",
            crate::logging::bounded_output(&output.stderr)
        ));
    }
    Ok(())
}

pub(crate) fn finish_mutation<T>(
    operation: Result<T, String>,
    restart: impl FnOnce() -> Result<bool, String>,
) -> Result<(T, bool), String> {
    match (operation, restart()) {
        (Ok(value), Ok(restarted)) => Ok((value, restarted)),
        (Err(error), Ok(_)) => Err(error),
        (Ok(_), Err(error)) => Err(format!(
            "Library mutation completed, but backend restart failed: {error}"
        )),
        (Err(error), Err(restart)) => {
            Err(format!("{error}; backend restart also failed: {restart}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PackageRegistry, REGISTRY_TEXT};

    #[test]
    fn mutation_restart_is_attempted_even_after_failure() {
        let called = std::cell::Cell::new(false);
        let result = super::finish_mutation::<()>(Err("resolver failed".into()), || {
            called.set(true);
            Ok(true)
        });
        assert!(called.get());
        assert_eq!(result, Err("resolver failed".into()));
        let combined = super::finish_mutation::<()>(Err("verification failed".into()), || {
            Err("restart failed".into())
        });
        assert_eq!(
            combined,
            Err("verification failed; backend restart also failed: restart failed".into())
        );
        let restart_only = super::finish_mutation(Ok(()), || Err("restart failed".into()));
        assert!(restart_only.unwrap_err().contains("backend restart failed"));
    }

    #[test]
    fn status_distinguishes_missing_incompatible_and_ready() {
        let registry = PackageRegistry::bundled().unwrap();
        let mut probes = vec![serde_json::json!({"version":"0.6.9", "compatible":true}); 7];
        probes[1] = serde_json::json!({"version":"0.2.12", "compatible":false});
        probes[2] = serde_json::json!({"version":null, "compatible":false});
        let bytes = serde_json::to_vec(&probes).unwrap();
        let status = super::parse_status(&bytes, &registry).unwrap();
        assert_eq!(status[0].state, "ready");
        assert_eq!(status[1].state, "incompatible");
        assert_eq!(status[2].state, "missing");
        assert!(super::parse_status(b"[]", &registry).is_err());
        assert!(super::parse_status(b"not json", &registry).is_err());
    }

    #[test]
    fn mutation_arguments_use_only_trusted_specs_and_keep_ttsforge_pinned() {
        let registry = PackageRegistry::bundled().unwrap();
        let python = std::path::Path::new("/managed/venv/bin/python");
        let all = super::mutation_args(
            python,
            &registry,
            None,
            super::PackageAction::Update,
            "0.5.3",
        )
        .unwrap();
        assert_eq!(all.iter().filter(|arg| *arg == "install").count(), 1);
        assert_eq!(
            all.iter().filter(|arg| *arg == "--upgrade-package").count(),
            registry.packages.len()
        );
        assert!(!all.iter().any(|arg| arg == "--reinstall-package"));
        assert!(all.contains(&"ttsforge[desktop]==0.5.3".to_string()));
        for package in &registry.packages {
            assert!(all.contains(&package.requirement));
        }
        let single = super::mutation_args(
            python,
            &registry,
            Some("voicerender"),
            super::PackageAction::Repair,
            "0.5.3",
        )
        .unwrap();
        assert!(single.contains(&"--reinstall-package".to_string()));
        assert_eq!(
            single
                .iter()
                .filter(|arg| arg.as_str() == "--reinstall-package")
                .count(),
            1
        );
        assert_eq!(
            single
                .iter()
                .filter(|arg| arg.as_str() == "--upgrade-package")
                .count(),
            0
        );
        assert!(single
            .windows(2)
            .any(|args| args == ["--reinstall-package", "voicerender"]));
        assert!(single.contains(&"voicerender>=0.2.13,<0.3".to_string()));
        assert!(super::mutation_args(
            python,
            &registry,
            Some("ttsforge"),
            super::PackageAction::Update,
            "0.5.3"
        )
        .is_err());
        assert!(super::mutation_args(
            python,
            &registry,
            None,
            super::PackageAction::Repair,
            "0.5.3"
        )
        .is_err());
    }

    #[test]
    fn bundled_registry_contains_bounded_required_packages() {
        let registry = PackageRegistry::bundled().unwrap();
        assert_eq!(registry.packages.len(), 7);
        assert_eq!(
            registry.get("voicerender").unwrap().requirement,
            "voicerender>=0.2.13,<0.3"
        );
        assert!(registry.get("ttsforge").is_err());
        assert!(registry.get("unknown").is_err());
    }

    #[test]
    fn rejects_duplicates_and_unsafe_requirements() {
        let duplicate = format!(
            "{REGISTRY_TEXT}\n{}",
            REGISTRY_TEXT
                .split_once("[[package]]")
                .unwrap()
                .1
                .split("[[package]]")
                .next()
                .map(|entry| format!("[[package]]{entry}"))
                .unwrap()
        );
        assert!(PackageRegistry::parse(&duplicate).is_err());
        for replacement in [
            "voicerender",
            "voicerender @ https://example.com/a.whl",
            "voicerender>=0.2.13",
            "voicerender>=0.2.13,<1; python_version>'3'",
        ] {
            assert!(PackageRegistry::parse(
                &REGISTRY_TEXT.replace("voicerender>=0.2.13,<0.3", replacement)
            )
            .is_err());
        }
        assert!(PackageRegistry::parse(
            &REGISTRY_TEXT.replace("id = \"readio\"", "id = \"ttsforge\"")
        )
        .is_err());
        assert!(PackageRegistry::parse(
            &REGISTRY_TEXT.replace("removable = false", "removable = true")
        )
        .is_err());
    }
}
