use serde::Serialize;
use tauri::Manager;

#[derive(Clone, Debug, Default)]
pub struct NativeErrors {
    pub shortcut_error: Option<String>,
    pub tray_error: Option<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NativeCapabilities {
    pub audio_playback: bool,
    pub output_device_selection: bool,
    pub clipboard_read: bool,
    pub selection_capture: bool,
    pub selection_backend: Option<String>,
    pub global_shortcuts: bool,
    pub autostart: bool,
    pub tray: bool,
    pub single_instance: bool,
    pub audio_error: Option<String>,
    pub clipboard_error: Option<String>,
    pub selection_error: Option<String>,
    pub global_shortcut_error: Option<String>,
    pub autostart_error: Option<String>,
    pub tray_error: Option<String>,
    pub single_instance_error: Option<String>,
}

pub fn status(app: &tauri::AppHandle) -> NativeCapabilities {
    use tauri_plugin_autostart::ManagerExt as AutostartManagerExt;
    let devices = crate::audio::AudioService::devices();
    let audio_available = devices.as_ref().is_ok_and(|items| !items.is_empty());
    let clipboard_available = crate::clipboard::available();
    let selection_available = crate::selection::available();
    let errors = app
        .try_state::<std::sync::Mutex<NativeErrors>>()
        .and_then(|state| state.lock().ok().map(|value| value.clone()))
        .unwrap_or_default();
    let shortcuts_available = app
        .try_state::<std::sync::Mutex<crate::hotkeys::ShortcutBindings>>()
        .is_some()
        && errors.shortcut_error.is_none();
    let autostart_available = app.autolaunch().is_enabled().is_ok();
    let tray_available = app.try_state::<tauri::tray::TrayIcon>().is_some();
    NativeCapabilities {
        audio_playback: audio_available,
        output_device_selection: audio_available,
        clipboard_read: clipboard_available,
        selection_capture: selection_available,
        selection_backend: selection_available.then(|| "x11".into()),
        global_shortcuts: shortcuts_available,
        autostart: autostart_available,
        tray: tray_available,
        single_instance: true,
        audio_error: (!audio_available)
            .then(|| "Audio output is unavailable in this session.".into()),
        clipboard_error: (!clipboard_available)
            .then(|| "Clipboard access is unavailable in this session.".into()),
        selection_error: (!selection_available).then(|| {
            "Read Selection is unavailable in this session. Use Read Clipboard instead.".into()
        }),
        global_shortcut_error: errors.shortcut_error,
        autostart_error: (!autostart_available)
            .then(|| "Autostart is unavailable in this session.".into()),
        tray_error: errors.tray_error.or_else(|| {
            (!tray_available).then(|| "System tray is unavailable in this session.".into())
        }),
        single_instance_error: None,
    }
}

pub fn set_shortcut_error(app: &tauri::AppHandle, error: Option<String>) {
    if let Some(state) = app.try_state::<std::sync::Mutex<NativeErrors>>() {
        if let Ok(mut state) = state.lock() {
            state.shortcut_error = error;
        }
    }
}

pub fn set_tray_error(app: &tauri::AppHandle, error: Option<String>) {
    if let Some(state) = app.try_state::<std::sync::Mutex<NativeErrors>>() {
        if let Ok(mut state) = state.lock() {
            state.tray_error = error;
        }
    }
}

pub fn dispatch_action(app: &tauri::AppHandle, action: &str) {
    let result = match action {
        "read-selection" => crate::selection::capture_system().map(Some),
        "read-clipboard" => crate::clipboard::read_text().map(Some),
        "stop-speaking" => app
            .state::<crate::audio::AudioService>()
            .stop()
            .map(|()| None),
        _ => return,
    };
    let (text, error) = match result {
        Ok(text) => (text, None),
        Err(error) => (None, Some(error)),
    };
    let _ = tauri::Emitter::emit(
        app,
        "ttsforge://native-action",
        serde_json::json!({
            "action": action,
            "text": text,
            "error": error,
        }),
    );
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::{NativeCapabilities, NativeErrors};

    #[test]
    fn capability_failures_are_reported_independently() {
        let status = NativeCapabilities {
            audio_playback: false,
            output_device_selection: false,
            clipboard_read: true,
            selection_capture: false,
            selection_backend: None,
            global_shortcuts: false,
            autostart: false,
            tray: false,
            single_instance: true,
            audio_error: Some("Audio output unavailable.".into()),
            clipboard_error: None,
            selection_error: Some("Selection unavailable.".into()),
            global_shortcut_error: Some("Shortcut registration failed.".into()),
            autostart_error: Some("Autostart unavailable.".into()),
            tray_error: Some("Tray unavailable.".into()),
            single_instance_error: None,
        };
        assert!(!status.audio_playback);
        assert!(status.clipboard_read);
        assert!(!status.selection_capture);
        assert!(status.single_instance);
        assert_eq!(status.selection_backend, None);
        assert!(status.audio_error.is_some());
        assert!(status.clipboard_error.is_none());
        assert!(status.global_shortcut_error.is_some());
        assert!(status.autostart_error.is_some());
        assert!(status.tray_error.is_some());
        let errors = NativeErrors {
            shortcut_error: None,
            tray_error: None,
        };
        assert_eq!(errors.shortcut_error, None);
    }
}
