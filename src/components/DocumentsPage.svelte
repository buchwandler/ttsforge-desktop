<script lang="ts">
  import { onDestroy } from "svelte";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import {
    createDocumentJob,
    getDocumentVoiceRequirements,
    inspectDocument,
    inspectVoiceProfile,
    preflightDocument,
    TtsForgeApiError
  } from "../lib/api";
  import type {
    DocumentInspection,
    DocumentPreflightRequest,
    DocumentVoiceRequirements,
    DocumentWorkflowPlan,
    JobStatus,
    VoiceProfile
  } from "../lib/types";
  import { isAbortError, LatestRequest } from "../lib/setup/latest-request";
  import { buildDocumentPreflightRequest, isSsmdSource } from "../lib/documents/workflow";
  import CastBuilder from "./CastBuilder.svelte";
  import SpeechReplacementsPanel from "./SpeechReplacementsPanel.svelte";

  export let backendReady = false;
  export let nativeFileActions = false;
  export let defaultOutputDirectory = "";
  export let onOpenAudiobooks: (path: string) => void;
  export let onJobSubmitted: (job: JobStatus) => void | Promise<void>;

  let sourcePath = "";
  let profilePath = "";
  let language = "";
  let variant = "default";
  let outputPath = "";
  let outputFormat = "";
  let bundlePath = "";
  let persistentWorkspace = false;
  let replaceOutput = false;
  let inspection: DocumentInspection | null = null;
  let voiceRequirements: DocumentVoiceRequirements | null = null;
  let voiceProfile: VoiceProfile | null = null;
  let preflight: DocumentWorkflowPlan | null = null;
  let preflightRequest: DocumentPreflightRequest | null = null;
  let sourceBusy = false;
  let profileBusy = false;
  let preflightBusy = false;
  let jobBusy = false;
  let error = "";
  let bookSource = false;
  let notice = "";

  const sourceRequests = new LatestRequest();
  const profileRequests = new LatestRequest();
  const preflightRequests = new LatestRequest();

  onDestroy(() => {
    sourceRequests.cancel();
    profileRequests.cancel();
    preflightRequests.cancel();
  });

  function clearPreflight(): void {
    preflightRequests.cancel();
    preflightBusy = false;
    preflight = null;
    preflightRequest = null;
  }

  function updateSourcePath(value: string): void {
    if (sourcePath !== value) {
      sourceRequests.cancel();
      sourceBusy = false;
    }
    sourcePath = value;
    bookSource = false;
    inspection = null;
    voiceRequirements = null;
    clearPreflight();
    notice = "";
  }

  async function chooseSource(): Promise<void> {
    if (!nativeFileActions) return;
    const selected = await open({
      multiple: false,
      directory: false,
      filters: [{
        name: "Documents",
        extensions: ["ssmd", "md", "markdown", "html", "htm", "txt", "pdf", "docx"]
      }]
    });
    if (typeof selected === "string") {
      updateSourcePath(selected);
      await inspectSelectedSource(selected);
    }
  }

  async function inspectSelectedSource(path = sourcePath): Promise<void> {
    const source = path.trim();
    if (!source || !backendReady || sourceBusy) return;
    updateSourcePath(source);

    const ticket = sourceRequests.begin();
    sourceBusy = true;
    error = "";
    notice = "";
    try {
      const result = await inspectDocument(source, ticket.signal);
      if (!sourceRequests.isCurrent(ticket.generation)) return;
      inspection = result;
      outputFormat = result.capabilities.default_output_format;
      persistentWorkspace = result.capabilities.persistent_workspace;
      if (isSsmdSource(source)) {
        const requirements = await getDocumentVoiceRequirements(source, ticket.signal);
        if (sourceRequests.isCurrent(ticket.generation)) voiceRequirements = requirements;
      }
    } catch (reason) {
      if (sourceRequests.isCurrent(ticket.generation) && !isAbortError(reason)) {
        if (reason instanceof TtsForgeApiError && reason.apiError.message.startsWith("This source is a book.")) {
          bookSource = true;
          error = reason.apiError.message;
        } else {
          error = reason instanceof Error ? reason.message : String(reason);
        }
      }
    } finally {
      if (sourceRequests.isCurrent(ticket.generation)) sourceBusy = false;
    }
  }

  function updateProfilePath(value: string): void {
    if (profilePath !== value) {
      profileRequests.cancel();
      profileBusy = false;
    }
    profilePath = value;
    voiceProfile = null;
    clearPreflight();
  }

  async function chooseVoiceProfile(): Promise<void> {
    if (!nativeFileActions) return;
    const selected = await open({
      multiple: false,
      directory: false,
      filters: [{ name: "Voice Profiles", extensions: ["toml", "json"] }]
    });
    if (typeof selected === "string") {
      updateProfilePath(selected);
      await inspectSelectedProfile(selected);
    }
  }

  async function inspectSelectedProfile(path = profilePath): Promise<void> {
    const selectedPath = path.trim();
    if (!selectedPath || !backendReady || profileBusy) return;
    const ticket = profileRequests.begin();
    profileBusy = true;
    error = "";
    clearPreflight();
    try {
      const result = await inspectVoiceProfile(selectedPath, ticket.signal);
      if (profileRequests.isCurrent(ticket.generation)) voiceProfile = result;
    } catch (reason) {
      if (profileRequests.isCurrent(ticket.generation) && !isAbortError(reason)) {
        error = reason instanceof Error ? reason.message : String(reason);
      }
    } finally {
      if (profileRequests.isCurrent(ticket.generation)) profileBusy = false;
    }
  }


  function acceptCreatedProfile(profile: VoiceProfile): void {
    profilePath = profile.path;
    voiceProfile = profile;
    clearPreflight();
  }

  async function chooseOutput(): Promise<void> {
    if (!nativeFileActions) return;
    const format = outputFormat.trim() || inspection?.capabilities.default_output_format || "mp3";
    const extension = format.replace(/^\./, "");
    const name = sourcePath.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, "") || "document";
    const defaultPath = outputPath || `${defaultOutputDirectory ? `${defaultOutputDirectory}/` : ""}${name}.${extension}`;
    const selected = await save({
      defaultPath,
      filters: [{ name: `${format.toUpperCase()} audio`, extensions: [extension] }]
    });
    if (typeof selected === "string") {
      outputPath = selected;
      clearPreflight();
    }
  }

  async function chooseWorkspace(): Promise<void> {
    if (!nativeFileActions) return;
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected === "string") {
      bundlePath = selected;
      clearPreflight();
    }
  }

  function draftRequest(): DocumentPreflightRequest | null {
    if (!inspection || !sourcePath.trim() || !profilePath.trim()) return null;
    return buildDocumentPreflightRequest(inspection, {
      source: sourcePath.trim(),
      profile: profilePath.trim(),
      language,
      bundle: bundlePath,
      persistentWorkspace,
      variant,
      output: outputPath,
      format: outputFormat,
      replaceOutput
    });
  }

  async function reviewDocument(): Promise<void> {
    const request = draftRequest();
    if (!request || preflightBusy || sourceBusy || profileBusy) return;
    const ticket = preflightRequests.begin();
    preflightBusy = true;
    error = "";
    notice = "";
    try {
      const result = await preflightDocument(request, ticket.signal);
      if (!preflightRequests.isCurrent(ticket.generation)) return;
      preflightRequest = request;
      preflight = result;
    } catch (reason) {
      if (preflightRequests.isCurrent(ticket.generation) && !isAbortError(reason)) {
        error = reason instanceof Error ? reason.message : String(reason);
      }
    } finally {
      if (preflightRequests.isCurrent(ticket.generation)) preflightBusy = false;
    }
  }

  async function renderDocument(): Promise<void> {
    if (!preflight?.executable || !preflightRequest || jobBusy) return;
    jobBusy = true;
    error = "";
    try {
      const created = await createDocumentJob({ request: preflightRequest });
      await onJobSubmitted(created);
      notice = "Document job submitted. Track progress and actions in Jobs.";
      clearPreflight();
    } catch (reason) {
      error = reason instanceof Error ? reason.message : String(reason);
    } finally {
      jobBusy = false;
    }
  }

  $: canReview = backendReady && !!draftRequest() && !sourceBusy && !profileBusy && !preflightBusy;
  $: canRender = !!preflight?.executable && !jobBusy;
</script>

<main class="dashboard">
  <section class="card span-2" aria-labelledby="documents-title">
    <div class="card-title-row">
      <div>
        <p class="eyebrow">One-off workflow</p>
        <h2 id="documents-title">Documents</h2>
      </div>
      {#if inspection}
        <span class="status-pill ok">{inspection.kind}</span>
      {/if}
    </div>

    <div class="document-form">
      <label>
        <span>Source path</span>
        <div class="inline-field">
          <input value={sourcePath} placeholder="/path/to/document.ssmd.md" disabled={sourceBusy} oninput={(event) => updateSourcePath(event.currentTarget.value)} />
          {#if nativeFileActions}
            <button class="secondary" type="button" disabled={!backendReady || sourceBusy} onclick={chooseSource}>Choose file</button>
          {/if}
          <button class="secondary" type="button" disabled={!backendReady || sourceBusy || !sourcePath.trim()} onclick={() => inspectSelectedSource()}>
            {sourceBusy ? "Inspecting…" : "Inspect"}
          </button>
        </div>
      </label>

      {#if inspection}
        <dl class="facts">
          <div><dt>Title</dt><dd>{typeof inspection.metadata.title === "string" ? inspection.metadata.title : "Not provided"}</dd></div>
          <div><dt>Language</dt><dd>{typeof inspection.metadata.language === "string" ? inspection.metadata.language : "Not provided"}</dd></div>
          <div><dt>Default output format</dt><dd>{inspection.capabilities.default_output_format}</dd></div>
          <div><dt>Persistent workspace</dt><dd>{inspection.capabilities.persistent_workspace ? "Supported" : "Not supported"}</dd></div>
          <div><dt>PDF adapter</dt><dd>{inspection.adapters.pdf.available ? "Available" : inspection.adapters.pdf.reason || "Unavailable"}</dd></div>
          <div><dt>DOCX adapter</dt><dd>{inspection.adapters.docx.available ? "Available" : inspection.adapters.docx.reason || "Unavailable"}</dd></div>
        </dl>
      {/if}
    </div>

    {#if voiceRequirements}
      <section class="role-summary" aria-labelledby="roles-title">
        <h3 id="roles-title">Logical voice roles</h3>
        {#if voiceRequirements.roles.length}
          <ul>
            {#each voiceRequirements.roles as role (role.name)}
              <li><strong>{role.name}</strong><span>{role.blocks} blocks</span></li>
            {/each}
          </ul>
        {:else}
          <p class="muted">The backend reported no explicit role requirements.</p>
        {/if}
        {#if voiceRequirements.default_role_candidate}
          <p class="muted">Backend default role: {voiceRequirements.default_role_candidate}</p>
        {/if}
      </section>
    {/if}


    {#if inspection && (!isSsmdSource(inspection.source) || voiceRequirements)}
      {#key inspection.source}
        <CastBuilder
          source={inspection.source}
          roles={voiceRequirements?.roles.length ? voiceRequirements.roles : [{ name: voiceRequirements?.default_role_candidate || "narrator", blocks: voiceRequirements?.implicit_blocks || 0 }]}
          defaultRole={voiceRequirements?.default_role_candidate || "narrator"}
          defaultLanguage={typeof inspection.metadata.language === "string" ? inspection.metadata.language : ""}
          ssmd={isSsmdSource(inspection.source)}
          useDocumentRoles={Boolean(voiceRequirements?.roles.length)}
          {backendReady}
          {nativeFileActions}
          onCreated={acceptCreatedProfile}
        />
      {/key}
    {/if}

    <section class="document-form" aria-labelledby="voice-profile-title">
      <h3 id="voice-profile-title">Voice Profile</h3>
      <label>
        <span>Profile path</span>
        <div class="inline-field">
          <input value={profilePath} placeholder="/path/to/voice-profile.renderprofile.toml" oninput={(event) => updateProfilePath(event.currentTarget.value)} />
          {#if nativeFileActions}
            <button class="secondary" type="button" disabled={profileBusy} onclick={chooseVoiceProfile}>Choose profile</button>
          {/if}
          <button class="secondary" type="button" disabled={!backendReady || profileBusy || !profilePath.trim()} onclick={() => inspectSelectedProfile()}>
            {profileBusy ? "Validating…" : "Validate profile"}
          </button>
        </div>
      </label>
      {#if voiceProfile}
        <p class="muted">Validated profile, default role: {voiceProfile.default_role}. Available bindings: {voiceProfile.roles.length}.</p>
        <ul class="profile-role-list">
          {#each voiceProfile.roles as role (role.role)}
            <li>{role.role}: {role.engine} / {role.target} / {role.voice || role.speaker || "default"}</li>
          {/each}
        </ul>
      {/if}
    </section>

    <section class="document-form" aria-labelledby="output-title">
      <h3 id="output-title">Output and workspace</h3>
      <div class="form-grid">
        <label>
          <span>Language override</span>
          <input bind:value={language} oninput={clearPreflight} />
        </label>
        <label>
          <span>Variant</span>
          <input bind:value={variant} oninput={clearPreflight} />
        </label>
        <label>
          <span>Output format, backend default: {inspection?.capabilities.default_output_format || "unknown"}</span>
          <input bind:value={outputFormat} oninput={clearPreflight} />
        </label>
        <label>
          <span>Output path</span>
          <div class="inline-field">
            <input bind:value={outputPath} placeholder="Leave empty for backend default" oninput={clearPreflight} />
            {#if nativeFileActions}
              <button class="secondary" type="button" disabled={!inspection} onclick={chooseOutput}>Choose output</button>
            {/if}
          </div>
        </label>
      </div>
      <label class="check-row">
        <input type="checkbox" bind:checked={persistentWorkspace} disabled={!inspection?.capabilities.persistent_workspace} onchange={clearPreflight} />
        Keep a persistent document workspace
      </label>
      {#if persistentWorkspace}
        <label>
          <span>Workspace bundle path</span>
          <div class="inline-field">
            <input bind:value={bundlePath} placeholder="Choose a persistent workspace directory" oninput={clearPreflight} />
            {#if nativeFileActions}
              <button class="secondary" type="button" onclick={chooseWorkspace}>Choose folder</button>
            {/if}
          </div>
        </label>
      {/if}
      <label class="check-row">
        <input type="checkbox" bind:checked={replaceOutput} onchange={clearPreflight} />
        Allow replacing an existing output
      </label>
    </section>


    {#if inspection}
      <SpeechReplacementsPanel initialSource={inspection.source} {nativeFileActions} {backendReady} />
    {/if}

    {#if error}
      <div class="error-box" role="alert">{error}</div>
    {#if bookSource}
      <div class="error-box" role="status">
        <p>This source belongs in the Audiobooks workflow.</p>
        <button class="secondary" type="button" onclick={() => onOpenAudiobooks(sourcePath)}>Open in Audiobooks</button>
      </div>
    {/if}
    {/if}
    {#if notice}
      <p class="muted" role="status">{notice}</p>
    {/if}

    <div class="actions">
      <button class="secondary" disabled={!canReview || (persistentWorkspace && !bundlePath.trim())} onclick={reviewDocument}>
        {preflightBusy ? "Checking workflow…" : "Review document workflow"}
      </button>
      {#if preflight}
        <span class="status-pill" class:ok={preflight.executable}>
          {preflight.executable ? "Ready" : "Action required"}
        </span>
        <span class="muted">Output: {preflight.output || "Selected by TTSForge"}. Workspace: {preflight.workspace_mode}.</span>
        <button class="primary" disabled={!canRender} onclick={renderDocument}>
          {jobBusy ? "Submitting…" : "Render document"}
        </button>
      {/if}
    </div>

    {#if preflight?.steps.length}
      <section class="workflow-plan" aria-label="Backend workflow plan">
        <h3>Backend workflow plan</h3>
        <ol>
          {#each preflight.steps as step (step.stage)}
            <li>
              <strong>{step.stage}</strong>
              <span>{step.action}: {step.reason}</span>
              {#each step.blockers as blocker}
                <span class="blocker">{blocker.message}</span>
              {/each}
            </li>
          {/each}
        </ol>
      </section>
    {/if}
    {#if preflight?.warnings.length}
      <ul class="warnings">
        {#each preflight.warnings as warning}
          <li>{warning}</li>
        {/each}
      </ul>
    {/if}
  </section>
</main>

<style>
  .document-form { display: grid; gap: 0.9rem; margin-top: 1.2rem; }
  .inline-field { display: flex; gap: 0.5rem; }
  .inline-field input { flex: 1; min-width: 0; }
  .check-row { display: flex; align-items: center; gap: 0.55rem; }
  .check-row input { width: auto; }
  .role-summary, .workflow-plan { margin-top: 1rem; }
  .role-summary ul, .profile-role-list, .workflow-plan ol, .warnings { display: grid; gap: 0.4rem; }
  .role-summary ul { list-style: none; padding: 0; }
  .role-summary li { display: flex; gap: 0.8rem; }
  .blocker { display: block; color: #ffb5a8; }
  @media (max-width: 720px) { .inline-field { align-items: stretch; flex-direction: column; } }
</style>
