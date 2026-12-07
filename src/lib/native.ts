import type { ManagedPackageStatus, MimoCredentialInput, MimoCredentialStatus } from "./types";
import { invoke } from "@tauri-apps/api/core";
import type { components } from "./api/generated";
import type { SpacyModel } from "./types";
import { inTauri } from "./runtime";

export interface NativeCapabilities {
  audioPlayback: boolean;
  outputDeviceSelection: boolean;
  clipboardRead: boolean;
  selectionCapture: boolean;
  selectionBackend: string | null;
  globalShortcuts: boolean;
  autostart: boolean;
  tray: boolean;
  singleInstance: boolean;
  audioError: string | null;
  clipboardError: string | null;
  selectionError: string | null;
  globalShortcutError: string | null;
  autostartError: string | null;
  trayError: string | null;
  singleInstanceError: string | null;
}

export interface AudioDevice {
  id: string;
  name: string;
}


export interface DiagnosticLogInfo {
  directory: string;
  runtimeLog: string;
  runtimeLogExists: boolean;
  runtimeLogBytes: number | null;
  backendLog: string;
  backendLogExists: boolean;
  backendLogBytes: number | null;
}

const unavailable: NativeCapabilities = {
  audioPlayback: false,
  outputDeviceSelection: false,
  clipboardRead: false,
  selectionCapture: false,
  selectionBackend: null,
  globalShortcuts: false,
  autostart: false,
  tray: false,
  singleInstance: false,
  audioError: null,
  clipboardError: null,
  selectionError: null,
  globalShortcutError: null,
  autostartError: null,
  trayError: null,
  singleInstanceError: null
};

export function nativeCapabilities(): Promise<NativeCapabilities> {
  return inTauri() ? invoke<NativeCapabilities>("native_capabilities") : Promise.resolve(unavailable);
}

export function diagnosticLogInfo(): Promise<DiagnosticLogInfo | null> {
  return inTauri() ? invoke<DiagnosticLogInfo>("diagnostic_log_info") : Promise.resolve(null);
}
export function listAudioDevices(): Promise<AudioDevice[]> {
  return inTauri() ? invoke<AudioDevice[]>("audio_devices") : Promise.resolve([]);


}


export function managedPackageStatus(): Promise<ManagedPackageStatus[]> {
  if (!inTauri()) return Promise.reject(new Error("Managed package management is unavailable in the browser."));
  return invoke<ManagedPackageStatus[]>("managed_package_status");
}

export function updateManagedPackage(packageId: string): Promise<ManagedPackageStatus[]> {
  if (!inTauri()) return Promise.reject(new Error("Managed package management is unavailable in the browser."));
  return invoke<ManagedPackageStatus[]>("update_managed_package", { packageId });
}

export function repairManagedPackage(packageId: string): Promise<ManagedPackageStatus[]> {
  if (!inTauri()) return Promise.reject(new Error("Managed package management is unavailable in the browser."));
  return invoke<ManagedPackageStatus[]>("repair_managed_package", { packageId });
}

export function updateManagedPackages(): Promise<ManagedPackageStatus[]> {
  if (!inTauri()) return Promise.reject(new Error("Managed package management is unavailable in the browser."));
  return invoke<ManagedPackageStatus[]>("update_managed_packages");
}

export function mimoCredentialStatus(): Promise<MimoCredentialStatus> {
  if (!inTauri()) return Promise.reject(new Error("MiMo credentials are only available in the desktop app."));
  return invoke<MimoCredentialStatus>("mimo_credential_status");
}

export function saveMimoCredentials(input: MimoCredentialInput): Promise<MimoCredentialStatus> {
  if (!inTauri()) return Promise.reject(new Error("MiMo credentials are only available in the desktop app."));
  return invoke<MimoCredentialStatus>("save_mimo_credentials", { input });
}

export function clearMimoCredentials(): Promise<MimoCredentialStatus> {
  if (!inTauri()) return Promise.reject(new Error("MiMo credentials are only available in the desktop app."));
  return invoke<MimoCredentialStatus>("clear_mimo_credentials");
}


export function installNativeSpacy(
  value: components["schemas"]["SpacyEnsureRequest"]
): Promise<SpacyModel> {
  if (!inTauri()) return Promise.reject(new Error("Native spaCy provisioning is unavailable in the browser."));
  return invoke<SpacyModel>("install_spacy_model", { language: value.language, tier: value.tier });
}

function base64(bytes: Uint8Array): string {
  let binary = "";
  for (let offset = 0; offset < bytes.length; offset += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(offset, offset + 0x8000));
  }
  return btoa(binary);
}

export async function playNativeAudio(audio: Blob, deviceId: string | null): Promise<void> {
  if (!inTauri()) throw new Error("Native audio playback is unavailable in the browser.");
  const encoded = base64(new Uint8Array(await audio.arrayBuffer()));
  await invoke("play_audio", { audioBase64: encoded, deviceId });
}

export function playNativeTestTone(deviceId: string | null): Promise<void> {
  if (!inTauri()) return Promise.reject(new Error("Native audio playback is unavailable in the browser."));
  return invoke("play_test_tone", { deviceId });
}

export function stopNativeAudio(): Promise<void> {
  if (!inTauri()) return Promise.resolve();
  return invoke("stop_audio");
}

export function readClipboardText(): Promise<string> {
  if (!inTauri()) return Promise.reject(new Error("Clipboard access is unavailable in the browser."));
  return invoke("read_clipboard");
}

export function readSelectedText(): Promise<string> {
  if (!inTauri()) return Promise.reject(new Error("Read Selection is unavailable in the browser. Use Read Clipboard instead."));
  return invoke("read_selection");
}

export function configureGlobalShortcuts(readSelection: string, stopSpeaking: string): Promise<void> {
  if (!inTauri()) return Promise.reject(new Error("Global shortcuts are unavailable in the browser."));
  return invoke("configure_global_shortcuts", { readSelection, stopSpeaking });
}

export function autostartEnabled(): Promise<boolean> {
  if (!inTauri()) return Promise.resolve(false);
  return invoke("autostart_enabled");
}

export function setAutostartEnabled(enabled: boolean): Promise<void> {
  if (!inTauri()) return Promise.reject(new Error("Autostart is unavailable in the browser."));
  return invoke("set_autostart_enabled", { enabled });
}
