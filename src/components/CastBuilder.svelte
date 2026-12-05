<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { save } from "@tauri-apps/plugin-dialog";
  import {
    createDocumentVoiceProfile,
    createVoiceProfile,
    listEngineOptions,
    listEngines,
    listTargets,
    listVoices,
    synthesizeSpeech
  } from "../lib/api";
  import { isAbortError, LatestRequest } from "../lib/setup/latest-request";
  import { aliasWouldCycle, buildCastBindings, buildCastPreviewRequest } from "../lib/documents/cast";
  import type {
    DocumentVoiceRequirements,
    DocumentVoiceProfileCreateRequest,
    EngineChoice,
    EngineOption,
    JsonValue,
    TargetChoice,
    VoiceChoice,
    VoiceProfile,
    VoiceProfileCreateRequest
  } from "../lib/types";
  import EngineOptionsEditor from "./EngineOptionsEditor.svelte";
  import VoiceSelector from "./VoiceSelector.svelte";

  export let source = "";
  export let roles: DocumentVoiceRequirements["roles"] = [];
  export let defaultRole: string | null = null;
  export let backendReady = false;
  export let nativeFileActions = false;
  export let defaultLanguage = "";
  export let ssmd = false;
  export let useDocumentRoles = false;
  export let onCreated: (profile: VoiceProfile) => void = () => {};

  const engineRequests = new LatestRequest();
  const targetRequests = new LatestRequest();
  const voiceRequests = new LatestRequest();
  const optionRequests = new LatestRequest();
  const previewRequests = new LatestRequest();
  const profileRequests = new LatestRequest();
  let engines: EngineChoice[] = [];
  let targets: TargetChoice[] = [];
  let voices: VoiceChoice[] = [];
  let engineOptions: EngineOption[] = [];
  let engine = "";
  let target = "";
  let voice = "";
  let language = "";
  let outputPath = "";
  let optionValues: Record<string, JsonValue> = {};
  let roleVoices: Record<string, string> = {};
  let aliases: Record<string, string> = {};
  let replaceExisting = false;
  let requestBusy = false;
  let previewBusy = false;
  let previewRole = "";
  let previewUrl = "";
  let error = "";
  let notice = "";

  $: effectiveDefaultRole = roles.some((role) => role.name === defaultRole)
    ? defaultRole as string
    : roles[0]?.name || "narrator";

  onMount(() => {
    if (defaultLanguage) language = defaultLanguage;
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
    profileRequests.cancel();
    targetRequests.cancel();
    voiceRequests.cancel();
    optionRequests.cancel();
    previewRequests.cancel();
    if (previewUrl) URL.revokeObjectURL(previewUrl);
  });

  function message(reason: unknown): string {
    return reason instanceof Error ? reason.message : String(reason);
  }

  function changeLanguage(value: string): void {
    language = value;
    selectEngine(engine);
  }

  function selectEngine(value: string): void {
    engine = value;
    error = "";
    roleVoices = {};
    optionValues = {};
    target = "";
    voice = "";
    targets = [];
    voices = [];
    engineOptions = [];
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
    target = value;
    error = "";
    roleVoices = {};
    optionValues = {};
    voice = "";
    voices = [];
    engineOptions = [];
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

  function selectVoice(value: string): void {
    voice = value;
    cancelPreview();
  }


  function cancelPreview(): void {
    previewRequests.cancel();
    previewBusy = false;
  }

  function setRoleVoice(role: string, value: string): void {
    roleVoices = { ...roleVoices, [role]: value };
    cancelPreview();
    if (value) aliases = { ...aliases, [role]: "" };
  }


  function setAlias(role: string, targetRole: string): void {
    if (targetRole && aliasWouldCycle(aliases, role, targetRole)) {
      error = `The alias for ${role} would create a cycle.`;
      return;
    }
    aliases = { ...aliases, [role]: targetRole };
    cancelPreview();
    if (targetRole) roleVoices = { ...roleVoices, [role]: "" };
    error = "";
  }


  async function previewVoice(role: string): Promise<void> {
    if (!engine || !target || !language.trim()) return;
    const request = buildCastPreviewRequest(aliases, role, roleVoices, voice, engine, target, language.trim(), optionValues);
    const ticket = previewRequests.begin();
    previewBusy = true;
    previewRole = role;
    error = "";
    try {
      const audio = await synthesizeSpeech(request, ticket.signal);
      if (!previewRequests.isCurrent(ticket.generation)) return;
      if (previewUrl) URL.revokeObjectURL(previewUrl);
      previewUrl = URL.createObjectURL(audio);
    } catch (reason) {
      if (previewRequests.isCurrent(ticket.generation) && !isAbortError(reason)) error = message(reason);
    } finally {
      if (previewRequests.isCurrent(ticket.generation)) previewBusy = false;
    }
  }

  async function chooseOutput(): Promise<void> {
    if (!nativeFileActions) return;
    try {
      const selected = await save({
        defaultPath: outputPath || `${source}.renderprofile.toml`,
        filters: [{ name: "TTSForge Voice Profile", extensions: ["toml"] }]
      });
      if (selected) outputPath = selected;
    } catch (reason) {
      error = message(reason);
    }
  }

  async function createProfile(): Promise<void> {
    if (!source || !outputPath.trim() || !engine || !target || !language.trim() || requestBusy) return;
    const roleNames = roles.length ? roles.map((role) => role.name) : ["narrator"];

    if (roleNames.some((role) => aliasWouldCycle(aliases, role, aliases[role] || ""))) {
      error = "Resolve alias cycles before saving this Voice Profile.";
      return;
    }

    const bindings = buildCastBindings(roleNames, roleVoices, aliases, voice, optionValues);
    const request: DocumentVoiceProfileCreateRequest = {
      source,
      output: outputPath.trim(),
      engine,
      target,
      language: language.trim(),
      voices: bindings.voices,
      aliases: bindings.aliases,
      options: bindings.options,
      default_role: effectiveDefaultRole,
      offline: false,
      refresh: false,
      replace: replaceExisting
    };
    const simpleRequest: VoiceProfileCreateRequest = {
      engine,
      target,
      language: language.trim(),
      output: outputPath.trim(),
      role: effectiveDefaultRole,
      voice: bindings.voices[effectiveDefaultRole] || null,
      options: optionValues,
      offline: false,
      refresh: false,
      replace: replaceExisting
    };

    requestBusy = true;
    error = "";
    const ticket = profileRequests.begin();
    notice = "";
    try {
      const profile = useDocumentRoles
        ? await createDocumentVoiceProfile(request, ticket.signal)
        : await createVoiceProfile(simpleRequest, ticket.signal);
      if (!profileRequests.isCurrent(ticket.generation)) return;
      onCreated(profile);
      notice = `Voice Profile validated by TTSForge: ${profile.path}`;
    } catch (reason) {
      if (profileRequests.isCurrent(ticket.generation) && !isAbortError(reason)) error = message(reason);
    } finally {
      if (profileRequests.isCurrent(ticket.generation)) requestBusy = false;
    }
  }
</script>

<section class="cast-builder" aria-label="Cast Builder">
  <div class="card-title-row">
    <div>
      <p class="eyebrow">{useDocumentRoles ? "SSMD role mapping" : ssmd ? "SSMD narrator profile" : "Document voice setup"}</p>
      <h3>{useDocumentRoles ? "Cast Builder" : "Voice Profile Builder"}</h3>
      {#if useDocumentRoles}
        <p class="muted">Bindings are saved as a separate Voice Profile. Authored SSMD role and prosody directives are not rewritten.</p>
      {:else}
        <p class="muted">Choose the narrator voice and engine options for this document. The source file remains unchanged.</p>
      {/if}
    </div>
  </div>

  <div class="form-grid">
    <label>
      <span>Profile language</span>
      <input value={language} oninput={(event) => changeLanguage(event.currentTarget.value)} placeholder="en-US" />
    </label>
    <label>
      <span>Voice Profile path</span>
      <input value={outputPath} oninput={(event) => outputPath = event.currentTarget.value} placeholder="/path/to/cast.renderprofile.toml" />
      <button class="secondary" type="button" disabled={!nativeFileActions} onclick={chooseOutput}>Choose profile path…</button>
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
    onVoice={selectVoice}
    onPreviewVoice={() => previewVoice(effectiveDefaultRole)}

  />

  <EngineOptionsEditor enabled={backendReady && Boolean(target)} options={engineOptions} values={optionValues} onChange={(value) => optionValues = value} />

  {#if useDocumentRoles && roles.length}
    <div class="role-table" role="table" aria-label="Voice role bindings">
      <div class="role-row role-header" role="row">
        <span role="columnheader">Logical role</span>
        <span role="columnheader">Voice binding</span>
        <span role="columnheader">Alias</span>
        <span role="columnheader">Preview</span>
      </div>
      {#each roles as role (role.name)}
        <div class="role-row" role="row">
          <div role="cell"><strong>{role.name} <small class="muted">({role.blocks} blocks)</small></strong></div>
          <div role="cell">
            <label>
              <span class="visually-hidden">Voice for {role.name}</span>
              <select value={roleVoices[role.name] || ""} disabled={!backendReady || !target || Boolean(aliases[role.name])} onchange={(event) => setRoleVoice(role.name, event.currentTarget.value)}>
                <option value="">Default: {voice || "engine default"}</option>
                {#each voices as item (item.id)}
                  <option value={item.id} disabled={!item.runtime_available}>{item.language_label || item.locale || item.language || item.id}</option>
                {/each}
              </select>
            </label>
          </div>
          <div role="cell">
            <label>
              <span class="visually-hidden">Alias for {role.name}</span>
              <select value={aliases[role.name] || ""} disabled={!backendReady || !target} onchange={(event) => setAlias(role.name, event.currentTarget.value)}>
                <option value="">No alias</option>
                {#each roles as candidate (candidate.name)}
                  {#if candidate.name !== role.name}
                    <option value={candidate.name} disabled={aliasWouldCycle(aliases, role.name, candidate.name)}>{candidate.name}</option>
                  {/if}
                {/each}
              </select>
            </label>
          </div>
          <button class="secondary" role="cell" type="button" disabled={!backendReady || !target || previewBusy} onclick={() => previewVoice(role.name)}>
            {previewBusy && previewRole === role.name ? "Preparing…" : "Preview"}
          </button>
        </div>
      {/each}
    </div>
  {/if}

  {#if previewUrl}
    <div class="preview-player" aria-live="polite">
      <span class="muted">Unsaved binding preview: {previewRole}</span>
      <audio controls src={previewUrl} aria-label={`Preview for ${previewRole}`}></audio>
    </div>
  {/if}

  <label class="replace-option">
    <input type="checkbox" bind:checked={replaceExisting} />
    <span>Replace the existing profile at this path</span>
  </label>
  <div class="actions">
    <button class="primary" type="button" disabled={!backendReady || !source || !outputPath.trim() || !engine || !target || !language.trim() || requestBusy} onclick={createProfile}>
      {requestBusy ? "Validating profile…" : "Create and validate Voice Profile"}
    </button>
  </div>

  {#if notice}<p class="muted" role="status">{notice}</p>{/if}
  {#if error}<div class="error-box" role="alert">{error}</div>{/if}
</section>

<style>
  .cast-builder { display: grid; gap: 1rem; margin-top: 1.25rem; padding: 1rem; border: 1px solid #293247; border-radius: 12px; background: #101520; }
  .cast-builder h3 { margin: 0.1rem 0 0.35rem; }
  .cast-builder .eyebrow, .cast-builder .muted { margin: 0; }
  .form-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(14rem, 1fr)); gap: 0.9rem; }
  label { display: grid; gap: 0.35rem; }
  .role-table { display: grid; border: 1px solid #293247; border-radius: 8px; overflow-x: auto; }
  .role-row { display: grid; grid-template-columns: minmax(9rem, 1fr) minmax(12rem, 1.5fr) minmax(9rem, 1fr) auto; align-items: center; gap: 0.7rem; padding: 0.65rem; border-bottom: 1px solid #293247; }
  .role-row:last-child { border-bottom: 0; }
  .role-header { color: #aeb8ca; font-size: 0.85rem; }
  .role-row small { display: block; }
  .replace-option { display: flex; align-items: center; gap: 0.5rem; }
  .actions { display: flex; justify-content: flex-end; }
  .preview-player { display: grid; gap: 0.4rem; }
  .preview-player audio { width: 100%; }
  .visually-hidden { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip: rect(0, 0, 0, 0); white-space: nowrap; border: 0; }
  @media (max-width: 760px) {
    .role-row { grid-template-columns: minmax(9rem, 1fr) minmax(12rem, 1.5fr); }
    .role-header { display: none; }
  }
</style>
