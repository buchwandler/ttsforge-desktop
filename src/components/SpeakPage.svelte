<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import {
    inspectVoiceProfile,
    listEngineOptions,
    listEngines,
    listTargets,
    listVoices,
    synthesizeSpeech
  } from "../lib/api";
  import { isAbortError, LatestRequest } from "../lib/setup/latest-request";
  import { createSpeakController } from "../lib/speak/controller";
  import { buildSpeakRequest } from "../lib/speak/request";
  import {
    listAudioDevices,
    nativeCapabilities,
    playNativeAudio,
    playNativeTestTone,
    readClipboardText,
    readSelectedText,
    stopNativeAudio
  } from "../lib/native";
  import type { AudioDevice, NativeCapabilities } from "../lib/native";
  import type { EngineChoice, EngineOption, JsonValue, TargetChoice, VoiceChoice, VoiceProfile } from "../lib/types";
  import type { SpeakPreferences } from "../lib/settings";
  import EngineOptionsEditor from "./EngineOptionsEditor.svelte";
  import VoiceSelector from "./VoiceSelector.svelte";

  export let backendReady = false;
  export let nativeFileActions = false;
  export let preferences: SpeakPreferences;
  export let onPreferencesChange: (value: SpeakPreferences) => void;
  export let nativeAction: { id: number; action: string; text: string | null; error: string | null } | null = null;

  let savedPreferences = preferences;
  let prefs: SpeakPreferences = { ...preferences, engineOptions: { ...preferences.engineOptions } };
  let text = "";
  let profile: VoiceProfile | null = null;
  let lastNativeActionId = 0;
  let profileBusy = false;
  let engines: EngineChoice[] = [];
  let targets: TargetChoice[] = [];
  let voices: VoiceChoice[] = [];
  let engineOptions: EngineOption[] = [];
  let error = "";
  let activeAudio: HTMLAudioElement | null = null;
  let finishPlayback: (() => void) | null = null;
  let playbackUrl = "";
  let capabilities: NativeCapabilities = {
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
  let devices: AudioDevice[] = [];
  let outputDeviceId = "";
  let audioError = "";

  const engineRequests = new LatestRequest();
  const targetRequests = new LatestRequest();
  const voiceRequests = new LatestRequest();
  const optionRequests = new LatestRequest();
  const profileRequests = new LatestRequest();

  const controller = createSpeakController(synthesizeSpeech, {
    play: playAudio,
    stop: stopAudio
  });
  const speakState = controller.state;

  $: if (preferences !== savedPreferences) {
    savedPreferences = preferences;
    prefs = { ...preferences, engineOptions: { ...preferences.engineOptions } };
  }
  $: if (nativeAction && nativeAction.id !== lastNativeActionId) {
    lastNativeActionId = nativeAction.id;
    if (nativeAction.action === "stop-speaking") controller.stop();
    if (nativeAction.text !== null) acceptReadText(nativeAction.text, nativeAction.action === "read-clipboard" ? "Clipboard" : "Selection");
    if (nativeAction.error) error = nativeAction.error;
  }

  onMount(() => {
    void loadNativeCapabilities();
    const ticket = engineRequests.begin();
    void listEngines(ticket.signal)
      .then((result) => {
        if (engineRequests.isCurrent(ticket.generation)) engines = result;
      })
      .catch((reason) => {
        if (engineRequests.isCurrent(ticket.generation) && !isAbortError(reason)) error = message(reason);
      });
    if (prefs.profilePath) void inspectProfile(prefs.profilePath);
  });

  onDestroy(() => {
    controller.dispose();
    engineRequests.cancel();
    targetRequests.cancel();
    voiceRequests.cancel();
    optionRequests.cancel();
    profileRequests.cancel();
  });

  async function loadNativeCapabilities(): Promise<void> {
    try {
      capabilities = await nativeCapabilities();
      if (capabilities.outputDeviceSelection) devices = await listAudioDevices();
    } catch (reason) {
      error = message(reason);
    }
  }

  function acceptReadText(value: string, source: string): void {
    if ([...value].length > prefs.maxCharacters) {
      error = `${source} text exceeds the ${prefs.maxCharacters}-character limit.`;
      return;
    }
    text = value;
    error = "";
  }

  async function readClipboard(): Promise<void> {
    try { acceptReadText(await readClipboardText(), "Clipboard"); }
    catch (reason) { error = message(reason); }
  }

  async function readSelection(): Promise<void> {
    try { acceptReadText(await readSelectedText(), "Selection"); }
    catch (reason) { error = message(reason); }
  }

  async function testOutput(): Promise<void> {
    try {
      audioError = "";
      await playNativeTestTone(outputDeviceId || null);
    } catch (reason) { audioError = message(reason); }
  }

  function message(reason: unknown): string {
    return reason instanceof Error ? reason.message : String(reason);
  }

  function playAudio(blob: Blob): Promise<void> {
    if (nativeFileActions) return playNativeAudio(blob, outputDeviceId || null);
    const url = URL.createObjectURL(blob);
    const audio = new Audio(url);
    activeAudio = audio;
    playbackUrl = url;
    return new Promise((resolve, reject) => {
      let settled = false;
      const finish = (failure?: Error): void => {
        if (settled) return;
        settled = true;
        audio.onended = null;
        audio.onerror = null;
        if (activeAudio === audio) activeAudio = null;
        if (playbackUrl === url) playbackUrl = "";
        URL.revokeObjectURL(url);
        finishPlayback = null;
        if (failure) reject(failure);
        else resolve();
      };
      finishPlayback = () => finish();
      audio.onended = () => finish();
      audio.onerror = () => finish(new Error("Audio playback failed."));
      void audio.play().catch((reason: unknown) => finish(reason instanceof Error ? reason : new Error("Audio playback failed.")));
    });
  }

  function stopAudio(): void {
    const audio = activeAudio;
    if (audio) {
      audio.pause();
      audio.removeAttribute("src");
      audio.load();
    }
    finishPlayback?.();
    if (nativeFileActions) void stopNativeAudio().catch((reason) => { audioError = message(reason); });
  }

  function updatePreferences(patch: Partial<SpeakPreferences>): void {
    prefs = { ...prefs, ...patch };
    onPreferencesChange(prefs);
  }

  function changeMode(value: string): void {
    controller.stop();
    updatePreferences({ mode: value === "direct" ? "direct" : "profile" });
  }

  function updateProfilePath(value: string): void {
    profileRequests.cancel();
    profileBusy = false;
    profile = null;
    controller.stop();
    updatePreferences({ profilePath: value, role: "" });
  }

  async function chooseProfile(): Promise<void> {
    if (!nativeFileActions) return;
    try {
      const selected = await open({ multiple: false, directory: false, filters: [{ name: "Voice Profiles", extensions: ["toml", "json"] }] });
      if (typeof selected === "string") {
        updateProfilePath(selected);
        await inspectProfile(selected);
      }
    } catch (reason) {
      error = message(reason);
    }
  }

  async function inspectProfile(path = prefs.profilePath): Promise<void> {
    const selected = path.trim();
    if (!selected || !backendReady || profileBusy) return;
    const ticket = profileRequests.begin();
    profileBusy = true;
    error = "";
    try {
      const result = await inspectVoiceProfile(selected, ticket.signal);
      if (profileRequests.isCurrent(ticket.generation)) {
        profile = result;
        const role = result.roles.some((item) => item.role === prefs.role) ? prefs.role : result.default_role;
        updatePreferences({ profilePath: result.path, role });
      }
    } catch (reason) {
      if (profileRequests.isCurrent(ticket.generation) && !isAbortError(reason)) error = message(reason);
    } finally {
      if (profileRequests.isCurrent(ticket.generation)) profileBusy = false;
    }
  }

  function selectEngine(value: string): void {
    controller.stop();
    updatePreferences({ engine: value, target: "", voice: "", engineOptions: {} });
    targets = [];
    voices = [];
    engineOptions = [];
    targetRequests.cancel();
    voiceRequests.cancel();
    optionRequests.cancel();
    if (!value || !prefs.language.trim()) return;
    const ticket = targetRequests.begin();
    void listTargets(value, prefs.language.trim(), ticket.signal)
      .then((result) => {
        if (targetRequests.isCurrent(ticket.generation)) targets = result;
      })
      .catch((reason) => {
        if (targetRequests.isCurrent(ticket.generation) && !isAbortError(reason)) error = message(reason);
      });
  }

  function selectTarget(value: string): void {
    controller.stop();
    updatePreferences({ target: value, voice: "", engineOptions: {} });
    voices = [];
    engineOptions = [];
    voiceRequests.cancel();
    optionRequests.cancel();
    if (!prefs.engine || !value || !prefs.language.trim()) return;
    const voiceTicket = voiceRequests.begin();
    void listVoices(prefs.engine, value, prefs.language.trim(), voiceTicket.signal)
      .then((result) => {
        if (voiceRequests.isCurrent(voiceTicket.generation)) voices = result;
      })
      .catch((reason) => {
        if (voiceRequests.isCurrent(voiceTicket.generation) && !isAbortError(reason)) error = message(reason);
      });
    const optionTicket = optionRequests.begin();
    void listEngineOptions(prefs.engine, value, optionTicket.signal)
      .then((result) => {
        if (optionRequests.isCurrent(optionTicket.generation)) engineOptions = result;
      })
      .catch((reason) => {
        if (optionRequests.isCurrent(optionTicket.generation) && !isAbortError(reason)) error = message(reason);
      });
  }

  function changeLanguage(value: string): void {
    updatePreferences({ language: value });
    if (prefs.mode === "direct") selectEngine(prefs.engine);
    controller.stop();
  }

  function updateEngineOptions(value: Record<string, JsonValue>): void {
    controller.stop();
    updatePreferences({ engineOptions: value });
  }

  async function previewSelectedVoice(): Promise<void> {
    const previewText = "This is a voice preview.";
    const previewPreferences: SpeakPreferences = { ...prefs, mode: "direct" };
    await controller.speak(previewText, buildSpeakRequest(previewText, previewPreferences), prefs.maxCharacters);
  }

  async function speak(): Promise<void> {
    error = "";
    if (!backendReady) return;
    if (prefs.mode === "profile" && !profile) {
      error = "Inspect a Voice Profile before speaking.";
      return;
    }
    if (prefs.mode === "direct" && (!prefs.engine || !prefs.target)) {
      error = "Select a direct voice engine and target.";
      return;
    }
    await controller.speak(text, buildSpeakRequest(text, prefs), prefs.maxCharacters);
  }
</script>

<main class="dashboard">
  <section class="card span-2 speak-page" aria-labelledby="speak-title">
    <div class="card-title-row">
      <div>
        <p class="eyebrow">Local speech</p>
        <h2 id="speak-title">Speak</h2>
        <p class="muted">Text is sent for transient synthesis and is not saved in application settings or job history.</p>
      </div>
    </div>

    <label class="mode-field">
      <span>Voice mode</span>
      <select value={prefs.mode} onchange={(event) => changeMode(event.currentTarget.value)}>
        <option value="profile">Saved Voice Profile</option>
        <option value="direct">Direct voice</option>
      </select>
    </label>

    {#if prefs.mode === "profile"}
      <section class="voice-mode" aria-label="Saved Voice Profile mode">
        <label>
          <span>Voice Profile</span>
          <div class="inline-field">
            <input value={prefs.profilePath} oninput={(event) => updateProfilePath(event.currentTarget.value)} placeholder="/path/to/profile.renderprofile.toml" />
            {#if nativeFileActions}<button class="secondary" type="button" disabled={profileBusy} onclick={chooseProfile}>Choose profile</button>{/if}
            <button class="secondary" type="button" disabled={!backendReady || profileBusy || !prefs.profilePath.trim()} onclick={() => inspectProfile()}>
              {profileBusy ? "Validating…" : "Validate profile"}
            </button>
          </div>
        </label>
        {#if profile}
          <label>
            <span>Role</span>
            <select value={prefs.role} onchange={(event) => { controller.stop(); updatePreferences({ role: event.currentTarget.value }); }}>
              {#each profile.roles as item (item.role)}<option value={item.role}>{item.role}</option>{/each}
            </select>
          </label>
          <p class="muted">Validated by TTSForge. Direct engine, target, voice, and options are not sent in this mode.</p>
        {/if}
      </section>
    {:else}
      <section class="voice-mode" aria-label="Direct voice mode">
        <label class="language-field"><span>Language</span><input value={prefs.language} oninput={(event) => changeLanguage(event.currentTarget.value)} /></label>
        <VoiceSelector
          enabled={backendReady && prefs.mode === "direct"}
          engine={prefs.engine}
          target={prefs.target}
          voice={prefs.voice}
          {engines}
          {targets}
          {voices}
          onEngine={selectEngine}
          onTarget={selectTarget}
          onVoice={(value) => { controller.stop(); updatePreferences({ voice: value }); }}
          onPreviewVoice={previewSelectedVoice}
        />
        <EngineOptionsEditor enabled={backendReady && Boolean(prefs.target)} options={engineOptions} values={prefs.engineOptions} onChange={updateEngineOptions} />
      </section>
    {/if}

    {#if capabilities.outputDeviceSelection}
      <div class="output-device">
        <label><span>Output device</span><select bind:value={outputDeviceId}><option value="">Default output</option>{#each devices as device (device.id)}<option value={device.id}>{device.name}</option>{/each}</select></label>
        <button class="secondary" type="button" disabled={!capabilities.audioPlayback} onclick={testOutput}>Test output</button>
      </div>
    {/if}

    <label class="text-field">
      <span>Text to speak</span>
      <textarea bind:value={text} rows="8" autocomplete="off" spellcheck="false" placeholder="Enter text for transient speech synthesis"></textarea>
    </label>
    <div class="text-controls">
      <span class="muted">{[...text].length} / {prefs.maxCharacters} characters</span>
      <label><span>Maximum characters</span><input type="number" min="1" value={prefs.maxCharacters} onchange={(event) => updatePreferences({ maxCharacters: Math.max(1, Math.floor(Number(event.currentTarget.value) || 1)) })} /></label>
    </div>
    <div class="actions">
      <button class="secondary" type="button" disabled={!nativeFileActions || !capabilities.clipboardRead} onclick={readClipboard}>Read Clipboard</button>
      <button class="secondary" type="button" disabled={!nativeFileActions || !capabilities.selectionCapture} onclick={readSelection}>Read Selection</button>
      <button class="secondary" type="button" disabled={$speakState.phase !== "synthesizing" && $speakState.phase !== "playing"} onclick={() => controller.stop()}>Stop</button>
      <button class="primary" type="button" disabled={!backendReady || !text.trim()} onclick={speak}>{$speakState.phase === "synthesizing" ? "Speak again" : "Speak"}</button>
    </div>
    <div class="status" role="status" aria-live="polite">Status: {$speakState.phase}</div>
    {#if $speakState.error}<div class="error-box" role="alert">{$speakState.error}</div>{/if}
    {#if error}<div class="error-box" role="alert">{error}</div>{/if}
    {#if audioError}<div class="error-box" role="alert">Audio: {audioError}</div>{/if}
  </section>
</main>

<style>
  .speak-page { display: grid; gap: 1rem; }
  .speak-page h2, .speak-page .muted { margin: 0; }
  .mode-field, .text-field, .language-field { display: grid; gap: 0.4rem; }
  .voice-mode { display: grid; gap: 0.9rem; padding: 1rem; border: 1px solid #293247; border-radius: 10px; }
  .inline-field { display: flex; gap: 0.5rem; flex-wrap: wrap; }
  .inline-field input { flex: 1 1 14rem; }
  textarea { width: 100%; resize: vertical; }
  .text-controls { display: flex; justify-content: space-between; align-items: end; gap: 1rem; }
  .text-controls label { display: grid; gap: 0.35rem; }
  .actions { display: flex; flex-wrap: wrap; gap: 0.5rem; justify-content: flex-end; }
  .status { color: #aeb8ca; }
  @media (max-width: 720px) { .text-controls { align-items: stretch; flex-direction: column; } }
</style>
