mod audio;
mod backend;
mod clipboard;
mod engines;
mod hotkeys;
mod instance;
mod logging;
mod native;
mod runtime;
mod selection;

use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State};

use backend::{BackendInfo, BackendState};
use engines::{
    EngineAction, EngineMutationResult, EnginePackageState, EnginePackageStatus,
    RuntimeMutationGate,
};
use runtime::RuntimeStatus;

#[tauri::command]
fn runtime_status(app: AppHandle) -> RuntimeStatus {
    runtime::status(&app)
}

#[tauri::command]
fn diagnostic_log_info(app: AppHandle) -> Result<logging::DiagnosticLogInfo, String> {
    logging::diagnostic_log_info(&app)
}

#[tauri::command]
fn engine_status(
    app: AppHandle,
    state: State<'_, Mutex<BackendState>>,
) -> Result<Vec<EnginePackageStatus>, String> {
    let mut backend = state
        .lock()
        .map_err(|_| "Backend state lock is poisoned.".to_string())?;
    engines::status(&app, &mut backend)
}

#[tauri::command]
async fn install_runtime(
    app: AppHandle,
    state: State<'_, Mutex<BackendState>>,
    mutation: State<'_, RuntimeMutationGate>,
) -> Result<RuntimeStatus, String> {
    let _guard = mutation.acquire()?;
    let backend_was_running = stop_backend_for_mutation(&state)?;
    let operation = async {
        let status = runtime::install(&app).await?;
        engines::reinstall_desired(&app).await?;
        Ok::<RuntimeStatus, String>(status)
    }
    .await;
    let restart = restart_backend_if_needed(&app, &state, backend_was_running);
    match (operation, restart) {
        (Ok(status), Ok(_)) => Ok(status),
        (Err(error), Ok(_)) => Err(error),
        (Ok(_), Err(error)) => Err(format!(
            "Runtime installation succeeded, but backend restart failed: {error}"
        )),
        (Err(error), Err(restart_error)) => Err(format!(
            "{error}; backend restart also failed: {restart_error}"
        )),
    }
}

fn should_clear_desired_engine_choices(reset_engine_choices: Option<bool>) -> bool {
    reset_engine_choices.unwrap_or(false)
}

#[tauri::command]
fn remove_runtime(
    app: AppHandle,
    state: State<'_, Mutex<BackendState>>,
    mutation: State<'_, RuntimeMutationGate>,
    reset_engine_choices: Option<bool>,
) -> Result<RuntimeStatus, String> {
    let _guard = mutation.acquire()?;
    let backend_was_running = stop_backend_for_mutation(&state)?;
    match runtime::remove(&app) {
        Ok(status) => {
            if should_clear_desired_engine_choices(reset_engine_choices) {
                engines::clear_desired(&app)?;
            }
            Ok(status)
        }
        Err(error) if backend_was_running => match restart_backend_if_needed(&app, &state, true) {
            Ok(_) => Err(error),
            Err(restart_error) => Err(format!(
                "{error}; backend restart also failed: {restart_error}"
            )),
        },
        Err(error) => Err(error),
    }
}

#[tauri::command]
async fn install_engine(
    app: AppHandle,
    state: State<'_, Mutex<BackendState>>,
    mutation: State<'_, RuntimeMutationGate>,
    engine_id: String,
) -> Result<EngineMutationResult, String> {
    mutate_engine(app, state, mutation, engine_id, EngineAction::Install).await
}

#[tauri::command]
async fn update_engine(
    app: AppHandle,
    state: State<'_, Mutex<BackendState>>,
    mutation: State<'_, RuntimeMutationGate>,
    engine_id: String,
) -> Result<EngineMutationResult, String> {
    mutate_engine(app, state, mutation, engine_id, EngineAction::Update).await
}

#[tauri::command]
async fn repair_engine(
    app: AppHandle,
    state: State<'_, Mutex<BackendState>>,
    mutation: State<'_, RuntimeMutationGate>,
    engine_id: String,
) -> Result<EngineMutationResult, String> {
    mutate_engine(app, state, mutation, engine_id, EngineAction::Repair).await
}

#[tauri::command]
async fn remove_engine(
    app: AppHandle,
    state: State<'_, Mutex<BackendState>>,
    mutation: State<'_, RuntimeMutationGate>,
    engine_id: String,
) -> Result<EngineMutationResult, String> {
    mutate_engine(app, state, mutation, engine_id, EngineAction::Remove).await
}

async fn mutate_engine(
    app: AppHandle,
    state: State<'_, Mutex<BackendState>>,
    mutation: State<'_, RuntimeMutationGate>,
    engine_id: String,
    action: EngineAction,
) -> Result<EngineMutationResult, String> {
    engines::validate_engine_id(&engine_id)?;
    let _guard = mutation.acquire()?;
    let backend_was_running = stop_backend_for_mutation(&state)?;
    let operation = engines::mutate(&app, &engine_id, action).await;
    let restart = restart_backend_if_needed(&app, &state, backend_was_running);
    if let Err(error) = operation {
        return match restart {
            Ok(_) => Err(error),
            Err(restart_error) => Err(format!(
                "{error}; backend restart also failed: {restart_error}"
            )),
        };
    }

    let (backend_restarted, mut message) = match restart {
        Ok(restarted) => (restarted, None),
        Err(error) => (
            false,
            Some(format!(
                "Engine package mutation succeeded, but backend restart failed: {error}"
            )),
        ),
    };
    let mut backend = state
        .lock()
        .map_err(|_| "Backend state lock is poisoned.".to_string())?;
    let mut result = engines::status_for_mutation(
        &app,
        &mut backend,
        &engine_id,
        backend_was_running,
        backend_restarted,
        message.take(),
    )?;
    let degraded = match action {
        EngineAction::Remove => result.status.catalog_installed == Some(true),
        EngineAction::Install | EngineAction::Update | EngineAction::Repair => matches!(
            result.status.state,
            EnginePackageState::Broken | EnginePackageState::Incompatible
        ),
    };
    if degraded {
        let reason = result
            .status
            .catalog_reason
            .as_deref()
            .unwrap_or("TTSForge did not report the expected engine state.");
        let message =
            format!("Package mutation succeeded, but engine health is degraded: {reason}");
        result.message = Some(match result.message.take() {
            Some(previous) => format!("{previous} {message}"),
            None => message,
        });
    }
    Ok(result)
}

fn stop_backend_for_mutation(state: &Mutex<BackendState>) -> Result<bool, String> {
    let mut backend = state
        .lock()
        .map_err(|_| "Backend state lock is poisoned.".to_string())?;
    let was_running = backend.info_if_running().is_some();
    if was_running {
        if backend.has_active_jobs()? {
            return Err(
                "engine_change_blocked_active_job: Wait for the current conversion to finish or cancel it before changing engines or the runtime.".into(),
            );
        }
        backend.stop();
    }
    Ok(was_running)
}

fn restart_backend_if_needed(
    app: &AppHandle,
    state: &Mutex<BackendState>,
    was_running: bool,
) -> Result<bool, String> {
    if !was_running {
        return Ok(false);
    }
    let mut backend = state
        .lock()
        .map_err(|_| "Backend state lock is poisoned.".to_string())?;
    backend.start(app)?;
    Ok(true)
}
#[tauri::command]
fn start_backend(
    app: AppHandle,
    state: State<'_, Mutex<BackendState>>,
    mutation: State<'_, RuntimeMutationGate>,
) -> Result<BackendInfo, String> {
    let _guard = mutation.acquire()?;
    let mut backend = state
        .lock()
        .map_err(|_| "Backend state lock is poisoned.".to_string())?;
    backend.start(&app)
}

#[tauri::command]
fn backend_status(state: State<'_, Mutex<BackendState>>) -> Result<Option<BackendInfo>, String> {
    let mut backend = state
        .lock()
        .map_err(|_| "Backend state lock is poisoned.".to_string())?;
    Ok(backend.info_if_running())
}

#[tauri::command]
fn stop_backend(state: State<'_, Mutex<BackendState>>) -> Result<(), String> {
    let mut backend = state
        .lock()
        .map_err(|_| "Backend state lock is poisoned.".to_string())?;
    backend.stop();
    Ok(())
}

#[tauri::command]
fn native_capabilities(app: AppHandle) -> native::NativeCapabilities {
    native::status(&app)
}

#[tauri::command]
fn audio_devices() -> Result<Vec<audio::AudioDevice>, String> {
    audio::AudioService::devices()
}

#[tauri::command]
async fn play_audio(
    audio_base64: String,
    device_id: Option<String>,
    service: State<'_, audio::AudioService>,
) -> Result<(), String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(audio_base64)
        .map_err(|_| "Synthesized audio payload is invalid.".to_string())?;
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || service.play_wav(bytes, device_id))
        .await
        .map_err(|_| "Audio playback task failed.".to_string())?
}

#[tauri::command]
async fn play_test_tone(
    device_id: Option<String>,
    service: State<'_, audio::AudioService>,
) -> Result<(), String> {
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || service.test_tone(device_id))
        .await
        .map_err(|_| "Audio test tone failed.".to_string())?
}

#[tauri::command]
fn stop_audio(service: State<'_, audio::AudioService>) -> Result<(), String> {
    service.stop()
}

#[tauri::command]
fn read_clipboard() -> Result<String, String> {
    clipboard::read_text()
}

#[tauri::command]
fn read_selection() -> Result<String, String> {
    selection::capture_system()
}

#[tauri::command]
fn configure_global_shortcuts(
    app: AppHandle,
    state: State<'_, Mutex<hotkeys::ShortcutBindings>>,
    read_selection: String,
    stop_speaking: String,
) -> Result<(), String> {
    let mut current = state
        .lock()
        .map_err(|_| "Shortcut state is unavailable.".to_string())?;
    let requested = hotkeys::ShortcutBindings {
        read_selection,
        stop_speaking,
    };
    match hotkeys::configure_app(&app, &current, requested) {
        Ok(bindings) => {
            *current = bindings;
            native::set_shortcut_error(&app, None);
            Ok(())
        }
        Err(error) => {
            native::set_shortcut_error(&app, Some(error.clone()));
            Err(error)
        }
    }
}

#[tauri::command]
fn autostart_enabled(app: AppHandle) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt as AutostartManagerExt;
    app.autolaunch()
        .is_enabled()
        .map_err(|_| "Autostart status is unavailable.".to_string())
}

#[tauri::command]
fn set_autostart_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt as AutostartManagerExt;
    let manager = app.autolaunch();
    if enabled {
        manager.enable()
    } else {
        manager.disable()
    }
    .map_err(|_| "Unable to update autostart.".to_string())
}

fn setup_tray(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let read_selection = MenuItem::with_id(
        app,
        "read-selection",
        "Read Selection",
        selection::available(),
        None::<&str>,
    )?;
    let read_clipboard = MenuItem::with_id(
        app,
        "read-clipboard",
        "Read Clipboard",
        clipboard::available(),
        None::<&str>,
    )?;
    let stop = MenuItem::with_id(app, "stop-speaking", "Stop Speaking", true, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", "Show TTSForge", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&read_selection, &read_clipboard, &stop, &show, &quit],
    )?;
    let icon = app.default_window_icon().cloned().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "TTSForge tray icon is not configured",
        )
    })?;
    let tray = TrayIconBuilder::new()
        .icon(icon)
        .menu(&menu)
        .tooltip("TTSForge Local Speech Studio")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "read-selection" => native::dispatch_action(app, "read-selection"),
            "read-clipboard" => native::dispatch_action(app, "read-clipboard"),
            "stop-speaking" => native::dispatch_action(app, "stop-speaking"),
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "quit" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                    let _ = window.close();
                }
            }
            _ => {}
        })
        .build(app)?;
    let _ = app.manage(tray);
    Ok(())
}
fn initialize_native(app: &mut tauri::App) {
    let bindings = hotkeys::ShortcutBindings::default();
    let error = hotkeys::register_initial(app.handle(), &bindings).err();
    if let Some(message) = &error {
        eprintln!("Global shortcuts unavailable: {message}");
    }
    native::set_shortcut_error(app.handle(), error);
    if std::env::args().any(|argument| argument == "--autostart") {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.hide();
        }
    }
}

fn show_instance_command(app: &AppHandle, args: Vec<String>, _working_directory: String) {
    if args.iter().any(|argument| argument == "--autostart") {
        return;
    }
    let command = instance::OpenCommand::parse_args(&args).unwrap_or(instance::OpenCommand::Show);
    if command != instance::OpenCommand::Show {
        let _ = app.emit("ttsforge://open-command", command.as_str());
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::should_clear_desired_engine_choices;

    #[test]
    fn runtime_removal_preserves_desired_engine_choices_by_default() {
        assert!(!should_clear_desired_engine_choices(None));
        assert!(!should_clear_desired_engine_choices(Some(false)));
        assert!(should_clear_desired_engine_choices(Some(true)));
    }
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg("--autostart")
                .build(),
        )
        .plugin(tauri_plugin_single_instance::init(show_instance_command))
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(BackendState::default()))
        .manage(RuntimeMutationGate::default())
        .manage(audio::AudioService::default())
        .manage(Mutex::new(hotkeys::ShortcutBindings::default()))
        .manage(Mutex::new(native::NativeErrors::default()))
        .setup(|app| {
            if let Err(error) = setup_tray(app) {
                native::set_tray_error(app.handle(), Some(error.to_string()));
                eprintln!("Tray unavailable: {error}");
            } else {
                native::set_tray_error(app.handle(), None);
            }
            initialize_native(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            runtime_status,
            diagnostic_log_info,
            engine_status,
            remove_runtime,
            install_runtime,
            install_engine,
            update_engine,
            repair_engine,
            remove_engine,
            backend_status,
            start_backend,
            stop_backend,
            native_capabilities,
            audio_devices,
            play_audio,
            play_test_tone,
            stop_audio,
            read_clipboard,
            read_selection,
            configure_global_shortcuts,
            autostart_enabled,
            set_autostart_enabled,
        ])
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                if let Ok(mut state) = window.state::<Mutex<BackendState>>().lock() {
                    state.stop();
                }
                let _ = window.state::<audio::AudioService>().stop();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building TTSForge");

    app.run(|app, event| {
        if matches!(
            event,
            tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
        ) {
            if let Some(state) = app.try_state::<Mutex<BackendState>>() {
                if let Ok(mut state) = state.lock() {
                    state.stop();
                }
            }
            if let Some(audio) = app.try_state::<audio::AudioService>() {
                let _ = audio.stop();
            }
        }
    });
}
