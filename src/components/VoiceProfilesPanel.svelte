<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import {
    createVoiceProfile,
    inspectVoiceProfile,
    listEngineOptions,
    listEngines,
    listTargets,
    listVoices,
    synthesizeSpeech
  } from "../lib/api";
  import { isAbortError, LatestRequest } from "../lib/setup/latest-request";
  import type { EngineChoice, EngineOption, JsonValue, VoiceProfile, VoiceProfileCreateRequest, TargetChoice, VoiceChoice } from "../lib/types";
  import EngineOptionsEditor from "./EngineOptionsEditor.svelte";
  import VoiceSelector from "./VoiceSelector.svelte";

  export let backendReady = false;
  export let nativeFileActions = false;

  const engineRequests = new LatestRequest();
  const targetRequests = new LatestRequest();
  const voiceRequests = new LatestRequest();
  const optionRequests = new LatestRequest();
  const inspectRequests = new LatestRequest();
  const createRequests = new LatestRequest();
  const previewRequests = new LatestRequest();
  let engines: EngineChoice[] = [];
  let targets: TargetChoice[] = [];
  let voices: VoiceChoice[] = [];
  let engineOptions: EngineOption[] = [];
  let engine = "";
  let target = "";
  let voice = "";
  let language = "en-US";
  let role = "narrator";
  let optionValues: Record<string, JsonValue> = {};
  let inspectPath = "";
  let outputPath = "";
  let inspectedProfile: VoiceProfile | null = null;
  let createdProfile: VoiceProfile | null = null;
  let inspectBusy = false;
  let createBusy = false;
  let previewBusy = false;
  let previewUrl = "";
  let replaceExisting = false;
  let notice = "";
  let error = "";

  onMount(() => {
    const ticket = engineRequests.begin();
    void listEngines(ticket.signal)
      .then((result) => {
        if (engineRequests.isCurrent(ticket.generation)) engines = result;
      })
      .catch((reason) => {
        if (engineRequests.isCurrent(ticket.generation) && !isAbortError(reason)) error = message(reason);
      });
  });

  onDestroy(() => {
    engineRequests.cancel();
    targetRequests.cancel();
    voiceRequests.cancel();
    optionRequests.cancel();
    inspectRequests.cancel();
    createRequests.cancel();
    previewRequests.cancel();
    if (previewUrl) URL.revokeObjectURL(previewUrl);
  });

  function message(reason: unknown): string {
    return reason instanceof Error ? reason.message : String(reason);
  }

  function invalidateCreate(): void {
    createRequests.cancel();
    createBusy = false;
    createdProfile = null;
  }

  function updateInspectPath(value: string): void {
    if (inspectPath !== value) {
      inspectRequests.cancel();
      inspectBusy = false;
      inspectedProfile = null;
      notice = "";
    }
    inspectPath = value;
  }

  function updateOutputPath(value: string): void {
    outputPath = value;
    replaceExisting = false;
    invalidateCreate();
  }

  function changeLanguage(value: string): void {
    language = value;
    invalidateCreate();
    selectEngine(engine);
  }

  function updateOptions(value: Record<string, JsonValue>): void {
    optionValues = value;
    invalidateCreate();
    cancelPreview();
  }
  function cancelPreview(): void {
    previewRequests.cancel();
    previewBusy = false;
  }

  function selectEngine(value: string): void {
    invalidateCreate();
    engine = value;
    target = "";
    voice = "";
    targets = [];
    voices = [];
    engineOptions = [];
    optionValues = {};
    error = "";
    targetRequests.cancel();
    voiceRequests.cancel();
    optionRequests.cancel();
    cancelPreview();
    if (!engine || !language.trim()) return;

    const ticket = targetRequests.begin();
    void listTargets(engine, language.trim(), ticket.signal)
      .then((result) => {
        if (targetRequests.isCurrent(ticket.generation)) targets = result;
      })
      .catch((reason) => {
        if (targetRequests.isCurrent(ticket.generation) && !isAbortError(reason)) error = message(reason);
      });
  }

  function selectTarget(value: string): void {
    invalidateCreate();
    target = value;
    voice = "";
    voices = [];
    engineOptions = [];
    optionValues = {};
    voiceRequests.cancel();
    optionRequests.cancel();
    cancelPreview();
    if (!engine || !target || !language.trim()) return;

    const voiceTicket = voiceRequests.begin();
    void listVoices(engine, target, language.trim(), voiceTicket.signal)
      .then((result) => {
        if (voiceRequests.isCurrent(voiceTicket.generation)) voices = result;
      })
      .catch((reason) => {
        if (voiceRequests.isCurrent(voiceTicket.generation) && !isAbortError(reason)) error = message(reason);
      });

    const optionTicket = optionRequests.begin();
    void listEngineOptions(engine, target, optionTicket.signal)
      .then((result) => {
        if (optionRequests.isCurrent(optionTicket.generation)) engineOptions = result;
      })
      .catch((reason) => {
        if (optionRequests.isCurrent(optionTicket.generation) && !isAbortError(reason)) error = message(reason);
      });
  }

  async function previewVoice(): Promise<void> {
    if (!engine || !target || !language.trim()) return;
    const ticket = previewRequests.begin();
    previewBusy = true;
    error = "";
    try {
      const audio = await synthesizeSpeech({
        text: "This is a voice preview.",
        engine,
        target,
        voice: voice || null,
        language: language.trim(),
        engine_options: optionValues,
        offline: false,
        refresh: false
      }, ticket.signal);
      if (!previewRequests.isCurrent(ticket.generation)) return;
      if (previewUrl) URL.revokeObjectURL(previewUrl);
      previewUrl = URL.createObjectURL(audio);
    } catch (reason) {
      if (previewRequests.isCurrent(ticket.generation) && !isAbortError(reason)) error = message(reason);
    } finally {
      if (previewRequests.isCurrent(ticket.generation)) previewBusy = false;
    }
  }

  async function chooseInspectProfile(): Promise<void> {
    if (!nativeFileActions) return;
    try {
      const selected = await open({ multiple: false, directory: false, filters: [{ name: "Voice Profiles", extensions: ["toml", "json"] }] });
      if (typeof selected === "string") {
        updateInspectPath(selected);
        await inspect(selected);
      }
    } catch (reason) {
      error = message(reason);
    }
  }

  async function inspect(path = inspectPath): Promise<void> {
    const selected = path.trim();
    if (!selected || !backendReady || inspectBusy) return;
    const ticket = inspectRequests.begin();
    inspectBusy = true;
    error = "";
    notice = "";
    try {
      const result = await inspectVoiceProfile(selected, ticket.signal);
      if (inspectRequests.isCurrent(ticket.generation)) {
        inspectedProfile = result;
        inspectPath = result.path;
        notice = "Voice Profile validated by TTSForge.";
      }
    } catch (reason) {
      if (inspectRequests.isCurrent(ticket.generation) && !isAbortError(reason)) error = message(reason);
    } finally {
      if (inspectRequests.isCurrent(ticket.generation)) inspectBusy = false;
    }
  }

  async function chooseOutput(): Promise<void> {
    if (!nativeFileActions) return;
    try {
      const selected = await save({
        defaultPath: outputPath || "voice-profile.renderprofile.toml",
        filters: [{ name: "Voice Profiles", extensions: ["toml"] }]
      });
      if (selected) updateOutputPath(selected);
    } catch (reason) {
      error = message(reason);
    }
  }

  async function createProfile(): Promise<void> {
    if (!backendReady || !outputPath.trim() || !engine || !target || !language.trim() || !role.trim() || createBusy) return;
    const ticket = createRequests.begin();
    createBusy = true;
    error = "";
    notice = "";
    const request: VoiceProfileCreateRequest = {
      engine,
      target,
      language: language.trim(),
      output: outputPath.trim(),
      role: role.trim(),
      voice: voice || null,
      options: optionValues,
      offline: false,
      refresh: false,
      replace: replaceExisting
    };
    try {
      const result = await createVoiceProfile(request, ticket.signal);
      if (createRequests.isCurrent(ticket.generation)) {
        createdProfile = result;
        notice = `Created and validated Voice Profile: ${result.path}`;
      }
    } catch (reason) {
      if (createRequests.isCurrent(ticket.generation) && !isAbortError(reason)) error = message(reason);
    } finally {
      if (createRequests.isCurrent(ticket.generation)) createBusy = false;
    }
  }
</script>

<section class="voice-profiles" aria-labelledby="voice-profiles-title">
  <div class="card-title-row">
    <div>
      <p class="eyebrow">Role → Voice mapping</p>
      <h3 id="voice-profiles-title">Voice Profiles</h3>
      <p class="muted">Inspect existing profiles or create a backend-validated narrator profile. Multi-role casts are created from Documents.</p>
    </div>
  </div>

  <label>
    <span>Inspect Voice Profile</span>
    <div class="inline-field">
      <input value={inspectPath} oninput={(event) => updateInspectPath(event.currentTarget.value)} placeholder="/path/to/profile.renderprofile.toml" />
      {#if nativeFileActions}<button class="secondary" type="button" disabled={inspectBusy} onclick={chooseInspectProfile}>Choose profile</button>{/if}
      <button class="secondary" type="button" disabled={!backendReady || inspectBusy || !inspectPath.trim()} onclick={() => inspect()}>{inspectBusy ? "Inspecting…" : "Inspect / Validate"}</button>
    </div>
  </label>

  {#if inspectedProfile}
    <div class="profile-details">
      <p>Profile ID: {inspectedProfile.profile_id || "not provided"} · Default role: {inspectedProfile.default_role}</p>
      <div class="role-list">
        {#each inspectedProfile.roles as item (item.role)}
          <article>
            <strong>{item.role}</strong>
            <span>{item.engine} / {item.target} / {item.language}</span>
            <span>{item.voice || item.speaker || "Engine default"}</span>
            <code>{JSON.stringify(item.options)}</code>
            {#if item.binding_details.alias}<small>Alias: {String(item.binding_details.alias)}</small>{/if}
          </article>
        {/each}
      </div>
    </div>
  {/if}

  <section class="create-profile" aria-labelledby="create-profile-title">
    <h4 id="create-profile-title">Create simple narrator Voice Profile</h4>
    <div class="form-grid">
      <label><span>Language</span><input bind:value={language} oninput={(event) => changeLanguage(event.currentTarget.value)} /></label>
      <label><span>Logical role</span><input bind:value={role} oninput={invalidateCreate} /></label>
      <label>
        <span>Output path</span>
        <div class="inline-field">
          <input value={outputPath} oninput={(event) => updateOutputPath(event.currentTarget.value)} placeholder="/path/to/profile.renderprofile.toml" />
          {#if nativeFileActions}<button class="secondary" type="button" onclick={chooseOutput}>Choose path</button>{/if}
        </div>
      </label>
    </div>
    <VoiceSelector
      enabled={backendReady && Boolean(language.trim())}
      {engine}
      {target}
      {voice}
      {engines}
      {targets}
      {voices}
      {previewBusy}
      onEngine={selectEngine}
      onTarget={selectTarget}
      onVoice={(value) => { voice = value; invalidateCreate(); cancelPreview(); } }
      onPreviewVoice={previewVoice}
    />
    <EngineOptionsEditor enabled={backendReady && Boolean(target)} options={engineOptions} values={optionValues} onChange={updateOptions} />
    {#if previewUrl}
      <div class="preview-player"><span class="muted">Transient voice preview</span><audio controls src={previewUrl} aria-label="Voice preview audio"></audio></div>
    {/if}
    <label class="check-row"><input type="checkbox" bind:checked={replaceExisting} /> Allow replacing an existing profile file</label>
    <div class="actions">
      <button class="primary" type="button" disabled={!backendReady || createBusy || !outputPath.trim() || !engine || !target || !language.trim() || !role.trim()} onclick={createProfile}>{createBusy ? "Creating…" : "Create and validate"}</button>
    </div>
    {#if createdProfile}
      <p class="muted">Created profile contains {createdProfile.roles.length} role binding(s). Path: {createdProfile.path}</p>
    {/if}
  </section>

  {#if notice}<p class="muted" role="status">{notice}</p>{/if}
  {#if error}<div class="error-box" role="alert">{error}</div>{/if}
</section>

<style>
  .voice-profiles { display: grid; gap: 1rem; }
  .voice-profiles h3, .voice-profiles h4, .voice-profiles .muted { margin: 0; }
  .voice-profiles label { display: grid; gap: 0.35rem; }
  .inline-field { display: flex; gap: 0.5rem; flex-wrap: wrap; }
  .inline-field input { flex: 1 1 14rem; }
  .create-profile, .profile-details { display: grid; gap: 0.9rem; border-top: 1px solid #293247; padding-top: 1rem; }
  .form-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(14rem, 1fr)); gap: 0.9rem; }
  .role-list { display: grid; gap: 0.6rem; }
  .role-list article { display: grid; grid-template-columns: minmax(8rem, 1fr) repeat(3, minmax(8rem, 1fr)); gap: 0.6rem; padding: 0.6rem; border-bottom: 1px solid #293247; }
  .role-list code { overflow-wrap: anywhere; }
  .check-row { display: flex !important; align-items: center; gap: 0.5rem; }
  .actions { display: flex; justify-content: flex-end; }
  .preview-player { display: grid; gap: 0.4rem; }
  .preview-player audio { width: 100%; }
  @media (max-width: 760px) { .role-list article { grid-template-columns: 1fr; } }
</style>
