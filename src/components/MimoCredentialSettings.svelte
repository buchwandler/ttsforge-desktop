<script lang="ts">
  import { onMount } from "svelte";
  import { clearMimoCredentials, mimoCredentialStatus, saveMimoCredentials } from "../lib/native";
  import type { MimoCredentialKind, MimoCredentialStatus } from "../lib/types";

  export let nativeDesktop = false;
  export let initialStatus: MimoCredentialStatus | null = null;

  let status = initialStatus;
  let credentialKind: MimoCredentialKind = initialStatus?.credentialKind ?? "pay_as_you_go";
  let apiKey = "";
  let baseUrl = initialStatus?.baseUrl ?? "";
  let loading = nativeDesktop && initialStatus === null;
  let busy = false;
  let error = "";
  let message = "";

  onMount(() => {
    if (nativeDesktop && initialStatus === null) void loadStatus();
  });

  async function loadStatus(): Promise<void> {
    loading = true;
    error = "";
    try {
      const current = await mimoCredentialStatus();
      status = current;
      if (current.configured) {
        credentialKind = current.credentialKind ?? "pay_as_you_go";
        baseUrl = current.baseUrl ?? "";
      }
    } catch (reason) {
      error = reason instanceof Error ? reason.message : String(reason);
    } finally {
      loading = false;
    }
  }

  async function save(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    busy = true;
    error = "";
    message = "";
    try {
      status = await saveMimoCredentials({
        credentialKind,
        apiKey,
        baseUrl: credentialKind === "token_plan" ? baseUrl : null
      });
      apiKey = "";
      message = "Credentials saved in the OS credential vault.";
    } catch (reason) {
      error = reason instanceof Error ? reason.message : String(reason);
    } finally {
      busy = false;
    }
  }

  async function removeCredential(): Promise<void> {
    busy = true;
    error = "";
    message = "";
    try {
      status = await clearMimoCredentials();
      apiKey = "";
      credentialKind = "pay_as_you_go";
      baseUrl = "";
      message = "MiMo credentials removed.";
    } catch (reason) {
      error = reason instanceof Error ? reason.message : String(reason);
    } finally {
      busy = false;
    }
  }
</script>

<section class="credential-card" aria-labelledby="mimo-credentials-title">
  <h3 id="mimo-credentials-title">MiMoSynth credentials</h3>
  {#if !nativeDesktop}
    <p class="muted">Credential management is available in the TTSForge Desktop app.</p>
  {:else}
    {#if loading}<p role="status">Checking saved credentials…</p>{/if}
    {#if status?.configured}
      <div class="configured" role="status">
        <strong>Credentials configured</strong>
        <span>{status.credentialKind === "token_plan" ? "Token Plan / subscription" : "Pay-as-you-go"}</span>
        {#if status.baseUrl}<code>{status.baseUrl}</code>{/if}
        <p>The saved key is held in the OS credential vault and is never displayed here.</p>
      </div>
    {:else if status && !loading}
      <p class="muted">No MiMo credentials are configured.</p>
    {/if}

    <form onsubmit={save}>
      <fieldset disabled={busy || loading}>
        <legend>Credential type</legend>
        <label class="choice"><input type="radio" name="mimo-credential-kind" value="pay_as_you_go" bind:group={credentialKind} /> Pay-as-you-go API key</label>
        <label class="choice"><input type="radio" name="mimo-credential-kind" value="token_plan" bind:group={credentialKind} /> Token Plan / subscription</label>
      </fieldset>

      {#if credentialKind === "token_plan"}
        <p class="eligibility-warning" role="note">Token Plan endpoints are supported technically. Plan eligibility and permitted use can change; verify that your subscription permits this application use.</p>
        <label>
          <span>Token Plan endpoint</span>
          <input bind:value={baseUrl} type="url" placeholder="https://token-plan-ams.xiaomimimo.com/v1" required />
        </label>
      {/if}

      <label>
        <span>API key</span>
        <input bind:value={apiKey} type="password" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder={status?.configured ? "Enter a new key to replace the saved key" : "Enter API key"} required />
      </label>
      <div class="actions">
        <button type="submit" disabled={busy || loading || apiKey.trim().length === 0}>{busy ? "Saving…" : status?.configured ? "Replace key" : "Save credentials"}</button>
        {#if status?.configured}
          <button class="secondary" type="button" disabled={busy || loading} onclick={removeCredential}>Remove credential</button>
        {/if}
      </div>
    </form>
    {#if message}<p role="status">{message}</p>{/if}
    {#if error}<p class="error-box" role="alert">{error}</p>{/if}
  {/if}
</section>

<style>
  .credential-card { display: grid; gap: 0.8rem; margin-top: 1.5rem; max-width: 42rem; }
  .credential-card h3 { margin: 0; }
  .credential-card form { display: grid; gap: 0.8rem; }
  .credential-card label { display: grid; gap: 0.4rem; color: #b7bfce; }
  .credential-card fieldset { display: grid; gap: 0.5rem; border: 1px solid #343b49; border-radius: 0.5rem; padding: 0.8rem; }
  .credential-card legend { color: #b7bfce; }
  .credential-card .choice { display: flex; align-items: center; gap: 0.5rem; }
  .configured { display: grid; gap: 0.35rem; padding: 0.8rem; border: 1px solid #343b49; border-radius: 0.5rem; }
  .configured p { margin: 0.25rem 0 0; }
  .eligibility-warning { margin: 0; padding: 0.7rem; border-left: 3px solid #d5a846; background: #292719; }
  .actions { display: flex; gap: 0.6rem; flex-wrap: wrap; }
  .muted { color: #8993a5; }
  @media (max-width: 600px) { .actions { flex-direction: column; align-items: stretch; } }
</style>
