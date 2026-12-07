<script lang="ts">
  import type { SpacyModel } from "../lib/types";
  import type { SpacyTier } from "../lib/speak/recovery";

  export let language: string;
  export let recommendedTier: SpacyTier;
  export let recommendedModel: string | null;
  export let inventory: SpacyModel[] | null = null;
  export let inventoryError = "";
  export let selectedTier: SpacyTier;
  export let busy = false;
  export let retryAvailable = true;
  export let installError = "";
  export let onTierChange: (tier: SpacyTier) => void;
  export let onInstall: () => void;

  const tiers: Array<{ tier: SpacyTier; label: string }> = [
    { tier: "sm", label: "Small" },
    { tier: "md", label: "Medium" },
    { tier: "lg", label: "Large" },
    { tier: "trf", label: "Transformer" }
  ];

  function modelForTier(tier: SpacyTier): SpacyModel | undefined {
    return inventory?.find((model) => model.tier === tier);
  }

  function modelName(tier: SpacyTier): string {
    return modelForTier(tier)?.model ?? (tier === recommendedTier ? recommendedModel ?? "Not reported" : "Not listed");
  }

  function modelStatus(tier: SpacyTier): string {
    if (inventory === null) return inventoryError ? "Inventory unavailable" : "Loading inventory";
    const model = modelForTier(tier);
    return model ? model.installed ? "Installed" : "Missing" : "Not listed";
  }

  function selectTier(value: string): void {
    const choice = tiers.find((item) => item.tier === value);
    if (choice) onTierChange(choice.tier);
  }
</script>

<section class="recovery-panel" aria-label="Required language model recovery">
  <p>This voice requires linguistic annotations for <code>{language}</code>.</p>
  <label>
    <span>Model to install</span>
    <select aria-label="Model to install" value={selectedTier} disabled={busy} onchange={(event) => selectTier(event.currentTarget.value)}>
      {#each tiers as item (item.tier)}
        <option value={item.tier}>{item.label} ({modelName(item.tier)}) · {modelStatus(item.tier)}</option>
      {/each}
    </select>
  </label>
  <ul aria-label="spaCy model inventory">
    {#each tiers as item (item.tier)}
      <li><span>{item.label}</span><code>{modelName(item.tier)}</code><strong>{modelStatus(item.tier)}</strong></li>
    {/each}
  </ul>
  {#if inventoryError}<p class="inventory-error">Could not load model inventory. The server recommendation remains available. {inventoryError}</p>{/if}
  {#if retryAvailable}
    <button class="secondary" type="button" disabled={busy} onclick={onInstall}>
      {busy ? `Installing ${selectedTier} model…` : "Install selected model and retry"}
    </button>
  {/if}
  {#if installError}<p class="install-error" role="alert">{installError}</p>{/if}
</section>

<style>
  .recovery-panel { display: grid; gap: 0.6rem; padding: 0.9rem; border: 1px solid #8a6b27; border-radius: 8px; background: #2a2416; }
  .recovery-panel p { margin: 0; }
  .recovery-panel code { color: #f0d48a; }
  .recovery-panel label { display: grid; gap: 0.35rem; }
  .recovery-panel ul { display: grid; gap: 0.35rem; margin: 0; padding: 0; list-style: none; }
  .recovery-panel li { display: grid; grid-template-columns: 7rem minmax(0, 1fr) 8rem; gap: 0.5rem; align-items: baseline; }
  .inventory-error, .install-error { color: #ff9a9a; }
</style>
