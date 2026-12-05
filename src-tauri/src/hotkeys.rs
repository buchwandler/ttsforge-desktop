use std::str::FromStr;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutBindings {
    pub read_selection: String,
    pub stop_speaking: String,
}

impl Default for ShortcutBindings {
    fn default() -> Self {
        Self {
            read_selection: "Ctrl+Alt+S".into(),
            stop_speaking: "Ctrl+Alt+X".into(),
        }
    }
}

pub trait ShortcutRegistrar {
    fn register(&mut self, action: &str, shortcut: &str) -> Result<(), String>;
    fn unregister(&mut self, shortcut: &str) -> Result<(), String>;
}

pub fn validate(bindings: &ShortcutBindings) -> Result<(), String> {
    let read = Shortcut::from_str(&bindings.read_selection)
        .map_err(|_| "Read Selection shortcut is invalid.".to_string())?;
    let stop = Shortcut::from_str(&bindings.stop_speaking)
        .map_err(|_| "Stop Speaking shortcut is invalid.".to_string())?;
    if read == stop {
        return Err("Read Selection and Stop Speaking shortcuts must be different.".into());
    }
    Ok(())
}

pub fn configure(
    registrar: &mut impl ShortcutRegistrar,
    current: &ShortcutBindings,
    requested: ShortcutBindings,
) -> Result<ShortcutBindings, String> {
    validate(&requested)?;
    for old in [&current.read_selection, &current.stop_speaking] {
        let _ = registrar.unregister(old);
    }
    if let Err(error) = registrar.register("read-selection", &requested.read_selection) {
        restore(registrar, current);
        return Err(format!(
            "Unable to register Read Selection shortcut: {error}"
        ));
    }
    if let Err(error) = registrar.register("stop-speaking", &requested.stop_speaking) {
        let _ = registrar.unregister(&requested.read_selection);
        restore(registrar, current);
        return Err(format!(
            "Unable to register Stop Speaking shortcut: {error}"
        ));
    }
    Ok(requested)
}

fn restore(registrar: &mut impl ShortcutRegistrar, old: &ShortcutBindings) {
    let _ = registrar.register("read-selection", &old.read_selection);
    let _ = registrar.register("stop-speaking", &old.stop_speaking);
}
pub fn register_initial(app: &AppHandle, bindings: &ShortcutBindings) -> Result<(), String> {
    validate(bindings)?;
    let mut registrar = TauriRegistrar { app };
    registrar.register("read-selection", &bindings.read_selection)?;
    if let Err(error) = registrar.register("stop-speaking", &bindings.stop_speaking) {
        let _ = registrar.unregister(&bindings.read_selection);
        return Err(error);
    }
    Ok(())
}

pub fn configure_app(
    app: &AppHandle,
    current: &ShortcutBindings,
    requested: ShortcutBindings,
) -> Result<ShortcutBindings, String> {
    let mut registrar = TauriRegistrar { app };
    configure(&mut registrar, current, requested)
}

struct TauriRegistrar<'a> {
    app: &'a AppHandle,
}

impl ShortcutRegistrar for TauriRegistrar<'_> {
    fn register(&mut self, action: &str, shortcut: &str) -> Result<(), String> {
        let action = action.to_string();
        let parsed =
            Shortcut::from_str(shortcut).map_err(|_| "Shortcut is invalid.".to_string())?;
        self.app
            .global_shortcut()
            .on_shortcut(parsed, move |app, _, event| {
                if event.state == ShortcutState::Pressed {
                    crate::native::dispatch_action(app, &action);
                }
            })
            .map_err(|_| "Shortcut registration failed.".to_string())
    }

    fn unregister(&mut self, shortcut: &str) -> Result<(), String> {
        let parsed =
            Shortcut::from_str(shortcut).map_err(|_| "Shortcut is invalid.".to_string())?;
        self.app
            .global_shortcut()
            .unregister(parsed)
            .map_err(|_| "Shortcut removal failed.".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::{configure, ShortcutBindings, ShortcutRegistrar};

    #[derive(Default)]
    struct FakeRegistrar {
        registered: Vec<String>,
        fail_on: Option<String>,
    }

    impl ShortcutRegistrar for FakeRegistrar {
        fn register(&mut self, _action: &str, shortcut: &str) -> Result<(), String> {
            if self.fail_on.as_deref() == Some(shortcut) {
                return Err("registration failed".into());
            }
            self.registered.push(shortcut.into());
            Ok(())
        }

        fn unregister(&mut self, shortcut: &str) -> Result<(), String> {
            self.registered.retain(|entry| entry != shortcut);
            Ok(())
        }
    }

    #[test]
    fn rejects_identical_shortcuts_before_mutating_current_bindings() {
        let old = ShortcutBindings::default();
        let mut registrar = FakeRegistrar {
            registered: vec![old.read_selection.clone(), old.stop_speaking.clone()],
            ..Default::default()
        };
        let requested = ShortcutBindings {
            read_selection: "Ctrl+Alt+Y".into(),
            stop_speaking: "Ctrl+Alt+Y".into(),
        };
        assert!(configure(&mut registrar, &old, requested).is_err());
        assert_eq!(
            registrar.registered,
            vec![old.read_selection, old.stop_speaking]
        );
    }

    #[test]
    fn restores_previous_shortcuts_after_partial_registration_failure() {
        let old = ShortcutBindings::default();
        let mut registrar = FakeRegistrar {
            registered: vec![old.read_selection.clone(), old.stop_speaking.clone()],
            fail_on: Some("Ctrl+Alt+Y".into()),
        };
        let requested = ShortcutBindings {
            read_selection: "Ctrl+Alt+Y".into(),
            stop_speaking: "Ctrl+Alt+Z".into(),
        };
        assert!(configure(&mut registrar, &old, requested).is_err());
        assert_eq!(
            registrar.registered,
            vec![old.read_selection, old.stop_speaking]
        );
    }
}
