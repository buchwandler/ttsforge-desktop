<script lang="ts">
  import type { ManagedPackageStatus } from "../lib/types";

  export let packages: ManagedPackageStatus[] = [];
  export let nativeDesktop = false;
  export let loading = false;
  export let busy = false;
  export let operation = "";
  export let message = "";
  export let onUpdate: (packageId: string) => void;
  export let onRepair: (packageId: string) => void;
  export let onUpdateAll: () => void;

  function stateLabel(state: ManagedPackageStatus["state"]): string {
    if (state === "ready") return "Compatible";
    if (state === "missing") return "Not installed";
    return "Incompatible";
  }
</script>

{#if nativeDesktop}
  <section class="card package-manager" aria-labelledby="python-libraries-title">
    <div class="card-title-row">
      <div>
        <p class="eyebrow">Managed runtime</p>
        <h2 id="python-libraries-title">Core Python libraries</h2>
      </div>
      <button class="secondary" type="button" disabled={busy || loading || packages.length === 0} onclick={onUpdateAll}>
        {operation === "all" ? "Updating…" : "Update all"}
      </button>
    </div>
    <p class="muted">Updates are limited to supported library versions. TTSForge stays pinned, and this does not rebuild or remove the managed runtime.</p>
    {#if loading}
      <p class="muted" role="status">Checking installed libraries…</p>
    {:else if packages.length === 0}
      <p class="muted" role="status">Install the managed runtime to inspect its Python libraries.</p>
    {:else}
      <ul class="package-list">
        {#each packages as pkg (pkg.id)}
          <li>
            <div class="package-details">
              <strong>{pkg.label}</strong>
              <span>{pkg.distribution} {pkg.installedVersion || "not installed"}</span>
              <span class="muted">Supported: {pkg.supportedRequirement}</span>
              <span class:ready={pkg.state === "ready"} class:problem={pkg.state !== "ready"}>{stateLabel(pkg.state)}</span>
            </div>
            <div class="package-actions">
              <button class="secondary" type="button" disabled={busy} onclick={() => onUpdate(pkg.id)}>
                {operation === `${pkg.id}:update` ? "Updating…" : "Update"}
              </button>
              <button class="secondary" type="button" disabled={busy} onclick={() => onRepair(pkg.id)}>
                {operation === `${pkg.id}:repair` ? "Repairing…" : "Repair"}
              </button>
            </div>
          </li>
        {/each}
      </ul>
    {/if}
    {#if message}<p class="notice" role="status">{message}</p>{/if}
  </section>
{/if}

<style>
  .package-manager { display: grid; gap: 1rem; }
  .package-manager h2 { margin: 0; }
  .package-manager > p { margin: 0; }
  .package-list { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.75rem; }
  .package-list li { display: flex; justify-content: space-between; align-items: center; gap: 1rem; padding: 0.85rem 0; border-top: 1px solid #29313e; }
  .package-details { display: grid; gap: 0.2rem; }
  .package-details > span { font-size: 0.9rem; }
  .ready { color: #82d6a5; }
  .problem { color: #f0bf74; }
  .package-actions { display: flex; gap: 0.5rem; }
  @media (max-width: 600px) { .package-list li { align-items: stretch; flex-direction: column; } }
</style>
