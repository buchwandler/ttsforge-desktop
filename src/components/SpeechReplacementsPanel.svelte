<script lang="ts">
  import { onDestroy } from "svelte";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { inspectSpeechInventory, inspectSpeechReplacementProfile, saveSpeechReplacementProfile } from "../lib/api";
  import { isAbortError, LatestRequest } from "../lib/setup/latest-request";
  import { inventoryStatus, replacementEntries, replacementMap, type ReplacementRule } from "../lib/profiles/speech";
  import type { SpeechInventory, SpeechInventoryRequest, SpeechReplacementProfile } from "../lib/types";

  export let initialSource = "";
  export let nativeFileActions = false;
  export let backendReady = false;

  let source = initialSource;
  let latestInitialSource = initialSource;
  let profilePath = "";
  let profile: SpeechReplacementProfile | null = null;
  let newProfile = false;
  let rules: ReplacementRule[] = [];
  let derivePossessives = true;
  let replacementView: "explicit" | "effective" = "explicit";
  let inventory: SpeechInventory | null = null;
  let chapters = "all";
  let language = "";
  let spacy: SpeechInventoryRequest["spacy"] = "off";
  let includeExisting = true;
  let maxContexts = 2;
  let replaceExisting = false;
  let profileBusy = false;
  let inventoryBusy = false;
  let dirty = false;
  let notice = "";
  let error = "";
  let nextRuleId = 0;

  const profileRequests = new LatestRequest();
  const inventoryRequests = new LatestRequest();

  $: if (initialSource !== latestInitialSource) {
    latestInitialSource = initialSource;
    source = initialSource;
    cancelInventory();
  }
  $: savedEffectiveEntries = profile ? replacementEntries(profile, "effective") : [];

  onDestroy(() => {
    profileRequests.cancel();
    inventoryRequests.cancel();
  });

  function message(reason: unknown): string {
    return reason instanceof Error ? reason.message : String(reason);
  }

  function cancelInventory(): void {
    inventoryRequests.cancel();
    inventoryBusy = false;
    inventory = null;
  }

  function updateSource(value: string): void {
    source = value;
    cancelInventory();
  }

  function updateProfilePath(value: string): void {
    if (profilePath !== value) {
      const keepDraft = dirty;
      profileRequests.cancel();
      profileBusy = false;
      profile = null;
      if (!keepDraft) rules = [];
      dirty = keepDraft;
      newProfile = keepDraft;
      replaceExisting = false;
      notice = "";
      cancelInventory();
    }
    profilePath = value;
  }

  async function chooseSource(): Promise<void> {
    if (!nativeFileActions) return;
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        filters: [{ name: "Documents", extensions: ["ssmd", "md", "markdown", "html", "htm", "txt", "pdf", "docx"] }]
      });
      if (typeof selected === "string") updateSource(selected);
    } catch (reason) {
      error = message(reason);
    }
  }

  async function chooseProfile(): Promise<void> {
    if (!nativeFileActions) return;
    try {
      const selected = await open({ multiple: false, directory: false, filters: [{ name: "Speech Replacements", extensions: ["toml"] }] });
      if (typeof selected === "string") {
        updateProfilePath(selected);
        await inspectProfile(selected);
      }
    } catch (reason) {
      error = message(reason);
    }
  }

  function adoptProfile(result: SpeechReplacementProfile): void {
    newProfile = false;
    profile = result;
    profilePath = result.path;
    derivePossessives = result.derive_possessives;
    rules = replacementEntries(result, "explicit").map(({ surface, spoken }) => ({ id: nextRuleId++, surface, spoken }));
    dirty = false;
    replacementView = "explicit";
    cancelInventory();
  }

  async function inspectProfile(path = profilePath): Promise<void> {
    const selected = path.trim();
    if (!selected || !backendReady || profileBusy) return;
    const ticket = profileRequests.begin();
    profileBusy = true;
    error = "";
    notice = "";
    try {
      const result = await inspectSpeechReplacementProfile(selected, ticket.signal);
      if (profileRequests.isCurrent(ticket.generation)) {
        adoptProfile(result);
        notice = "Saved Speech Replacements profile validated by TTSForge.";
      }
    } catch (reason) {
      if (profileRequests.isCurrent(ticket.generation) && !isAbortError(reason)) error = message(reason);
    } finally {
      if (profileRequests.isCurrent(ticket.generation)) profileBusy = false;
    }
  }

  function startNewProfile(): void {
    profile = null;
    newProfile = true;
    rules = [];
    derivePossessives = true;
    dirty = true;
    replacementView = "explicit";
    error = "";
    notice = "";
    cancelInventory();
  }

  function markDirty(): void {
    dirty = true;
    cancelInventory();
  }

  function addRule(): void {
    cancelInventory();
    rules = [...rules, { id: nextRuleId++, surface: "", spoken: "" }];
    dirty = true;
    replacementView = "explicit";
  }

  function updateRule(id: number, field: "surface" | "spoken", value: string): void {
    cancelInventory();
    rules = rules.map((rule) => rule.id === id ? { ...rule, [field]: value } : rule);
    dirty = true;
  }

  function removeRule(id: number): void {
    cancelInventory();
    rules = rules.filter((rule) => rule.id !== id);
    dirty = true;
  }

  async function saveProfile(path = profilePath, replace = replaceExisting): Promise<void> {
    const selected = path.trim();
    if (!selected || !backendReady || profileBusy) return;
    let replacements: Record<string, string>;
    try {
      replacements = replacementMap(rules);
    } catch (reason) {
      error = message(reason);
      return;
    }

    const ticket = profileRequests.begin();
    profileBusy = true;
    error = "";
    notice = "";
    try {
      const result = await saveSpeechReplacementProfile({
        path: selected,
        derive_possessives: derivePossessives,
        replacements,
        replace
      }, ticket.signal);
      if (profileRequests.isCurrent(ticket.generation)) {
        adoptProfile(result);
        notice = "Saved and validated by TTSForge.";
      }
    } catch (reason) {
      if (profileRequests.isCurrent(ticket.generation) && !isAbortError(reason)) error = message(reason);
    } finally {
      if (profileRequests.isCurrent(ticket.generation)) profileBusy = false;
    }
  }

  async function saveAs(): Promise<void> {
    if (!nativeFileActions) return;
    try {
      const selected = await save({
        defaultPath: profilePath || "speech-replacements.toml",
        filters: [{ name: "Speech Replacements", extensions: ["toml"] }]
      });
      if (selected) await saveProfile(selected, replaceExisting);
    } catch (reason) {
      error = message(reason);
    }
  }

  async function scan(): Promise<void> {
    if (!source.trim() || !backendReady || inventoryBusy || dirty || (profilePath.trim() && !profile)) return;
    const ticket = inventoryRequests.begin();
    inventoryBusy = true;
    error = "";
    notice = "";
    try {
      const result = await inspectSpeechInventory({
        source: source.trim(),
        speech_profile: profile?.path || null,
        chapters: chapters.trim() || "all",
        language: language.trim() || null,
        spacy,
        include_existing: includeExisting,
        max_contexts: maxContexts
      }, ticket.signal);
      if (inventoryRequests.isCurrent(ticket.generation)) {
        inventory = result;
        notice = `Scanned ${result.candidates.length} speech-risk candidates.`;
      }
    } catch (reason) {
      if (inventoryRequests.isCurrent(ticket.generation) && !isAbortError(reason)) error = message(reason);
    } finally {
      if (inventoryRequests.isCurrent(ticket.generation)) inventoryBusy = false;
    }
  }
</script>

<section class="speech-replacements" aria-labelledby="replacements-title">
  <div class="card-title-row">
    <div>
      <p class="eyebrow">Pronunciation &amp; Replacements</p>
      <h3 id="replacements-title">Speech Replacements</h3>
      <p class="muted">A replacement profile changes spoken preparation, not visible source text.</p>
    </div>
  </div>

  <div class="form-grid">
    <label>
      <span>Speech Replacement profile</span>
      <div class="inline-field">
        <input value={profilePath} oninput={(event) => updateProfilePath(event.currentTarget.value)} placeholder="/path/to/speech-replacements.toml" />
        {#if nativeFileActions}<button class="secondary" type="button" disabled={profileBusy || dirty} onclick={chooseProfile}>Choose profile</button>{/if}
        <button class="secondary" type="button" disabled={!backendReady || profileBusy || !profilePath.trim() || dirty} onclick={() => inspectProfile()}>
          {profileBusy ? "Working…" : "Inspect / Validate"}
        </button>
      </div>
    </label>
    {#if profilePath.trim() && !profile}<small class="muted">Inspect the selected profile before using it in a scan.</small>{/if}
    <label>
      <span>Document source</span>
      <div class="inline-field">
        <input value={source} oninput={(event) => updateSource(event.currentTarget.value)} placeholder="/path/to/document.ssmd.md" />
        {#if nativeFileActions}<button class="secondary" type="button" onclick={chooseSource}>Choose source</button>{/if}
      </div>
    </label>
  </div>

  {#if !profile && !newProfile}
    <button class="secondary" type="button" disabled={!backendReady || !profilePath.trim()} onclick={startNewProfile}>Create new profile</button>
  {/if}
  {#if profile || newProfile}
    {#if profile}
      <div class="profile-summary">
        <span>{Object.keys(profile.replacements).length} explicit rules</span>
        <span>{Object.keys(profile.effective_replacements).length} effective rules</span>
        <span>Fingerprint: {profile.fingerprint}</span>
        <span>{profile.valid ? "Backend validated" : "Invalid"}</span>
      </div>
    {:else}
      <p class="muted">Unsaved profile draft. TTSForge will validate it when saved.</p>
    {/if}
    <label class="check-row">
      <input type="checkbox" bind:checked={derivePossessives} onchange={markDirty} />
      Derive possessive forms
    </label>
    <div class="tabs" role="tablist" aria-label="Replacement rules view">
      <button class:active={replacementView === "explicit"} role="tab" aria-selected={replacementView === "explicit"} onclick={() => replacementView = "explicit"}>Explicit</button>
      <button class:active={replacementView === "effective"} role="tab" aria-selected={replacementView === "effective"} disabled={!profile || newProfile} onclick={() => replacementView = "effective"}>Effective</button>
    </div>
    {#if replacementView === "explicit"}
      <div class="rules" aria-label="Explicit replacement rules">
        {#each rules as rule (rule.id)}
          <div class="rule-row">
            <label><span>Surface</span><input value={rule.surface} oninput={(event) => updateRule(rule.id, "surface", event.currentTarget.value)} /></label>
            <label><span>Spoken form</span><input value={rule.spoken} oninput={(event) => updateRule(rule.id, "spoken", event.currentTarget.value)} /></label>
            <button class="secondary" type="button" onclick={() => removeRule(rule.id)}>Remove</button>
          </div>
        {/each}
      </div>
      <button class="secondary" type="button" onclick={addRule}>Add replacement</button>
    {:else}
      {#if dirty}<p class="muted">Effective rules reflect the last backend-validated profile. Save to refresh them.</p>{/if}
      <div class="rules" aria-label="Effective replacement rules">
        {#each savedEffectiveEntries as rule (rule.surface)}
          <div class="effective-row"><code>{rule.surface}</code><span>{rule.spoken}</span><small>{profile?.replacements[rule.surface] === rule.spoken ? "explicit" : "derived"}</small></div>
        {/each}
      </div>
    {/if}
    <label class="check-row">
      <input type="checkbox" bind:checked={replaceExisting} />
      Allow replacing an existing profile file
    </label>
    <div class="actions">
      <button class="secondary" type="button" disabled={!backendReady || profileBusy || !profilePath.trim() || dirty || !profile} onclick={() => inspectProfile()}>
        Validate saved profile
      </button>
      <button class="primary" type="button" disabled={!backendReady || profileBusy || !profilePath.trim() || (!dirty && Boolean(profile))} onclick={() => saveProfile()}>
        {profileBusy ? "Saving…" : "Save"}
      </button>
      <button class="secondary" type="button" disabled={!nativeFileActions || profileBusy} onclick={saveAs}>Save As…</button>
    </div>
  {/if}

  <section class="inventory" aria-labelledby="inventory-title">
    <h4 id="inventory-title">Source-aware speech-risk inventory</h4>
    <div class="form-grid inventory-options">
      <label><span>Chapters</span><input bind:value={chapters} placeholder="all or 5-17" oninput={cancelInventory} /></label>
      <label><span>Language</span><input bind:value={language} placeholder="Use source language" oninput={cancelInventory} /></label>
      <label>
        <span>spaCy model</span>
        <select bind:value={spacy} onchange={cancelInventory}>
          <option value="off">off</option><option value="auto">auto</option>
          <option value="sm">sm</option><option value="md">md</option><option value="lg">lg</option><option value="trf">trf</option>
        </select>
      </label>
      <label><span>Maximum contexts</span><input type="number" min="1" max="10" bind:value={maxContexts} oninput={cancelInventory} /></label>
    </div>
    <label class="check-row"><input type="checkbox" bind:checked={includeExisting} onchange={cancelInventory} /> Include existing source substitutions</label>
    {#if dirty}<p class="muted">Save changes before scanning to use this profile.</p>{/if}
    <div class="actions">
      <button class="primary" type="button" disabled={!backendReady || inventoryBusy || !source.trim() || dirty || (Boolean(profilePath.trim()) && !profile)} onclick={scan}>
        {inventoryBusy ? "Scanning…" : "Scan document"}
      </button>
    </div>

    {#if inventory}
      <p class="muted">Source: {inventory.source}. Chapters: {inventory.chapters.join(", ") || "none"}. Profile: {inventory.profile?.path || "none"}.</p>
      {#if inventory.candidates.length}
        <div class="inventory-table" role="table" aria-label="Speech-risk candidates">
          <div class="inventory-row inventory-header" role="row">
            <span role="columnheader">Surface</span><span role="columnheader">Count / signals</span><span role="columnheader">Existing spoken</span><span role="columnheader">Profile</span><span role="columnheader">Status</span>
          </div>
          {#each inventory.candidates as candidate (candidate.surface)}
            <details class="candidate">
              <summary class="inventory-row" role="row">
                <div role="cell"><strong>{candidate.surface}</strong></div>
                <span role="cell">{candidate.count} · {candidate.reasons.join(", ")}</span>
                <span role="cell">{candidate.existing_spoken_forms.join(", ") || "—"}</span>
                <span role="cell">{candidate.profile_replacement || "—"}</span>
                <span role="cell" class:shadowed={candidate.profile_shadowed}>{inventoryStatus(candidate)}</span>
              </summary>
              <div class="occurrences">
                {#if candidate.profile_shadowed}
                  <p class="shadow-note">Source substitution takes precedence. Selected profile entry is shadowed here.</p>
                {/if}
                {#each candidate.occurrences as occurrence, index (`${occurrence.section_id}-${occurrence.section_index}-${index}`)}
                  <article>
                    <p>{occurrence.context}</p>
                    <small>Section {occurrence.section_id} · paragraph {occurrence.paragraph_index ?? "unknown"}</small>
                    <small>POS: {occurrence.pos || "unknown"} · proper noun: {occurrence.proper_noun === null ? "unknown" : occurrence.proper_noun ? "yes" : "no"} · lemma: {occurrence.lemma || "unknown"}</small>
                  </article>
                {/each}
              </div>
            </details>
          {/each}
        </div>
      {:else}
        <p class="muted">No speech-risk candidates were returned.</p>
      {/if}
    {/if}
  </section>

  {#if notice}<p class="muted" role="status">{notice}</p>{/if}
  {#if error}<div class="error-box" role="alert">{error}</div>{/if}
</section>

<style>
  .speech-replacements { display: grid; gap: 1rem; margin-top: 1.25rem; padding: 1rem; border: 1px solid #293247; border-radius: 12px; background: #101520; }
  .speech-replacements h3, .speech-replacements h4, .speech-replacements .muted { margin: 0; }
  .form-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(14rem, 1fr)); gap: 0.9rem; }
  label { display: grid; gap: 0.35rem; }
  .inline-field { display: flex; gap: 0.5rem; flex-wrap: wrap; }
  .inline-field input { flex: 1 1 14rem; }
  .profile-summary { display: flex; gap: 0.8rem; flex-wrap: wrap; color: #aeb8ca; }
  .check-row { display: flex; align-items: center; gap: 0.5rem; }
  .tabs { display: flex; gap: 0.4rem; border-bottom: 1px solid #293247; }
  .tabs button { background: transparent; color: #aeb8ca; border: 0; border-bottom: 2px solid transparent; padding: 0.55rem 0.8rem; }
  .tabs button.active { color: #fff; border-color: #8e9df7; }
  .rules { display: grid; gap: 0.45rem; }
  .rule-row, .effective-row { display: grid; grid-template-columns: minmax(10rem, 1fr) minmax(10rem, 1fr) auto; gap: 0.65rem; align-items: end; padding: 0.5rem; border-bottom: 1px solid #293247; }
  .effective-row { grid-template-columns: minmax(10rem, 1fr) minmax(10rem, 1fr) auto; align-items: center; }
  .actions { display: flex; gap: 0.5rem; flex-wrap: wrap; justify-content: flex-end; }
  .inventory { display: grid; gap: 0.75rem; border-top: 1px solid #293247; padding-top: 1rem; }
  .inventory-table { display: grid; border: 1px solid #293247; border-radius: 8px; overflow-x: auto; }
  .inventory-row { display: grid; grid-template-columns: minmax(8rem, 1fr) minmax(10rem, 1.4fr) minmax(9rem, 1fr) minmax(8rem, 1fr) minmax(9rem, 1fr); gap: 0.6rem; align-items: center; padding: 0.65rem; }
  .inventory-header { color: #aeb8ca; font-size: 0.85rem; }
  .candidate { border-top: 1px solid #293247; }
  .candidate summary { cursor: pointer; }
  .candidate .shadowed { color: #f2c879; }
  .occurrences { display: grid; gap: 0.65rem; padding: 0.7rem 1rem 1rem; }
  .occurrences article { display: grid; gap: 0.2rem; padding-left: 0.6rem; border-left: 2px solid #394560; }
  .occurrences p { margin: 0; }
  .occurrences small { color: #aeb8ca; }
  .shadow-note { color: #f2c879; }
  @media (max-width: 760px) {
    .inventory-header { display: none; }
    .inventory-row { grid-template-columns: minmax(8rem, 1fr) minmax(10rem, 1.4fr); }
    .rule-row, .effective-row { grid-template-columns: 1fr; }
  }
</style>
