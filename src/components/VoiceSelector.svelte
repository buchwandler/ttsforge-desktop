<script lang="ts">
  import type { EngineChoice, TargetChoice, VoiceChoice } from "../lib/types";

  export let enabled = false;
  export let engine = "";
  export let target = "";
  export let voice = "";
  export let engines: EngineChoice[] = [];
  export let targets: TargetChoice[] = [];
  export let voices: VoiceChoice[] = [];
  export let previewBusy = false;
  export let onEngine: (value: string) => void;
  export let onTarget: (value: string) => void;
  export let onVoice: (value: string) => void;
  export let onPreviewVoice: () => void;
  export let onManageEngines: (() => void) | null = null;
</script>

<div class="selector-grid">
  <label>
    <span>Engine</span>
    <select value={engine} disabled={!enabled} onchange={(event) => onEngine(event.currentTarget.value)}>
      <option value="">Select engine</option>
      {#each engines as item (item.id)}
        <option value={item.id} disabled={!item.runnable} title={item.reason || undefined}>
          {item.id}{item.installed ? "" : " (not installed)"}
        </option>
      {/each}
    </select>
  </label>

  {#if engines.some((item) => !item.installed || !item.runnable) && onManageEngines}
    <div class="engine-management">
      <p class="muted">Some engine integrations are missing or unavailable.</p>
      <button class="secondary" type="button" disabled={!enabled} onclick={() => onManageEngines?.()}>Manage engines</button>
    </div>
  {/if}

  <label>
    <span>Target</span>
    <select value={target} disabled={!enabled || !engine} onchange={(event) => onTarget(event.currentTarget.value)}>
      <option value="">Select target</option>
      {#each targets as item (item.id)}
        <option value={item.id} disabled={!item.runtime_available || item.reference_only}>
          {item.id} · {item.status}
        </option>
      {/each}
    </select>
  </label>

  <label>
    <span>Voice</span>
    <select value={voice} disabled={!enabled || !target} onchange={(event) => onVoice(event.currentTarget.value)}>
      <option value="">Default voice</option>
      {#each voices as item (item.id)}
        <option value={item.id} disabled={!item.runtime_available}>
          {item.language_label || item.locale || item.language || item.id}{item.default ? " · default" : ""}
        </option>
      {/each}
    </select>
    {#if voices.length}
      <button class="secondary" type="button" disabled={!enabled || !voice || previewBusy} onclick={onPreviewVoice}>
        {previewBusy ? "Preparing preview…" : "Preview voice"}
      </button>
    {/if}
  </label>
</div>

<style>
  .selector-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(13rem, 1fr)); gap: 0.9rem; }
  .engine-management { align-self: end; }
  .engine-management p { margin: 0 0 6px; }
</style>
