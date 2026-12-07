<script lang="ts">
  import { onMount } from "svelte";
  import { autostartEnabled, configureGlobalShortcuts, setAutostartEnabled } from "../lib/native";
  import MimoCredentialSettings from "./MimoCredentialSettings.svelte";
  import type { NativePreferences } from "../lib/settings";

  export let libraryRoot = "";
  export let nativeFileActions = false;
  export let defaultOutputDirectory = "";
  export let speechProfilesDirectory = "";
  export let nativePreferences: NativePreferences;
  export let onLibraryRoot: (value: string) => void;
  export let onDefaultOutputDirectory: (value: string) => void;
  export let onBrowseLibrary: () => void;
  export let onBrowseOutput: () => void;
  export let onBrowseSpeechProfiles: () => void;
  export let onSpeechProfilesDirectory: (value: string) => void;
  export let onNativePreferences: (value: NativePreferences) => void;

  let savedNativePreferences = nativePreferences;
  let readSelectionShortcut = nativePreferences.readSelectionShortcut;
  let stopSpeakingShortcut = nativePreferences.stopSpeakingShortcut;
  let startAtLogin = nativePreferences.startAtLogin;
  let shortcutError = "";
  let autostartError = "";

  $: if (nativePreferences !== savedNativePreferences) {
    savedNativePreferences = nativePreferences;
    readSelectionShortcut = nativePreferences.readSelectionShortcut;
    stopSpeakingShortcut = nativePreferences.stopSpeakingShortcut;
    startAtLogin = nativePreferences.startAtLogin;
  }

  onMount(() => {
    if (!nativeFileActions) return;
    void autostartEnabled().then((enabled) => { startAtLogin = enabled; }).catch((reason) => {
      autostartError = reason instanceof Error ? reason.message : String(reason);
    });
  });

  async function saveShortcuts(): Promise<void> {
    try {
      await configureGlobalShortcuts(readSelectionShortcut, stopSpeakingShortcut);
      onNativePreferences({ ...nativePreferences, readSelectionShortcut, stopSpeakingShortcut });
      shortcutError = "";
    } catch (reason) {
      shortcutError = reason instanceof Error ? reason.message : String(reason);
    }
  }

  async function updateAutostart(enabled: boolean): Promise<void> {
    try {
      await setAutostartEnabled(enabled);
      startAtLogin = enabled;
      onNativePreferences({ ...nativePreferences, startAtLogin: enabled });
      autostartError = "";
    } catch (reason) {
      autostartError = reason instanceof Error ? reason.message : String(reason);
    }
  }
</script>

<section class="card" aria-labelledby="settings-title">
  <p class="eyebrow">Preferences</p>
  <h2 id="settings-title">Settings</h2>
  <div class="settings-grid">
    <label>
      <span>Library folder</span>
      <div class="field-row">
        <input value={libraryRoot} placeholder="Choose a TTSForge project folder" oninput={(event) => onLibraryRoot(event.currentTarget.value)} />
        <button class="secondary" type="button" disabled={!nativeFileActions} onclick={onBrowseLibrary}>Choose folder</button>
      </div>
    </label>
    <label>
      <span>Default output folder</span>
      <div class="field-row">
        <input value={defaultOutputDirectory} placeholder="Use the backend default" oninput={(event) => onDefaultOutputDirectory(event.currentTarget.value)} />
        <button class="secondary" type="button" disabled={!nativeFileActions} onclick={onBrowseOutput}>Choose folder</button>
      </div>
    </label>
    <label>
      <span>Speech profiles folder</span>
      <div class="field-row">
        <input value={speechProfilesDirectory} placeholder="Optional folder containing speech profiles" oninput={(event) => onSpeechProfilesDirectory(event.currentTarget.value)} />
        <button class="secondary" type="button" disabled={!nativeFileActions} onclick={onBrowseSpeechProfiles}>Choose folder</button>
      </div>
    </label>
  </div>
  <MimoCredentialSettings nativeDesktop={nativeFileActions} />
  <div class="native-settings">
    <h3>Native integrations</h3>
    <label class="toggle"><input type="checkbox" checked={startAtLogin} disabled={!nativeFileActions} onchange={(event) => updateAutostart(event.currentTarget.checked)} /><span>Start TTSForge at login</span></label>
    {#if autostartError}<p class="error-box" role="alert">Autostart: {autostartError}</p>{/if}
    <div class="shortcut-grid">
      <label><span>Read Selection shortcut</span><input bind:value={readSelectionShortcut} disabled={!nativeFileActions} /></label>
      <label><span>Stop Speaking shortcut</span><input bind:value={stopSpeakingShortcut} disabled={!nativeFileActions} /></label>
    </div>
    <button class="secondary" type="button" disabled={!nativeFileActions} onclick={saveShortcuts}>Save shortcuts</button>
    {#if shortcutError}<p class="error-box" role="alert">Shortcuts: {shortcutError}</p>{/if}
  </div>
  <p class="muted">The TTSForge backend remains the source of truth for project and output defaults. These preferences only prefill folder selection.</p>
</section>

<style>
  .settings-grid { display: grid; gap: 1rem; max-width: 54rem; }
  .settings-grid label, .native-settings label { display: grid; gap: 0.4rem; color: #b7bfce; }
  .field-row { display: flex; gap: 0.5rem; }
  .field-row input { min-width: 0; flex: 1; }
  .native-settings { display: grid; gap: 0.8rem; margin-top: 1.5rem; }
  .native-settings h3 { margin: 0; }
  .shortcut-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(14rem, 1fr)); gap: 0.8rem; }
  .toggle { display: flex !important; align-items: center; }
  @media (max-width: 600px) { .field-row { flex-direction: column; } }
</style>
