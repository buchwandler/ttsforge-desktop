<script lang="ts">
  export let language: string;
  export let model: string | null;
  export let busy = false;
  export let retryAvailable = true;
  export let installError = "";
  export let onInstall: () => void;
</script>

<section class="recovery-panel" aria-label="Required language model recovery">
  {#if model}
    <p>This voice requires linguistic annotations. The local language model <code>{model}</code> is not installed.</p>
  {:else}
    <p>This voice requires linguistic annotations. Install the recommended local language model for <code>{language}</code>.</p>
  {/if}
  {#if retryAvailable}
    <button class="secondary" type="button" disabled={busy} onclick={onInstall}>
      {busy ? "Installing required language model…" : "Install required language model"}
    </button>
  {/if}
  {#if installError}<p class="install-error" role="alert">{installError}</p>{/if}
</section>

<style>
  .recovery-panel { display: grid; gap: 0.6rem; padding: 0.9rem; border: 1px solid #8a6b27; border-radius: 8px; background: #2a2416; }
  .recovery-panel p { margin: 0; }
  .recovery-panel code { color: #f0d48a; }
  .install-error { color: #ff9a9a; }
</style>
