<script lang="ts">
  import SpeechReplacementsPanel from "./SpeechReplacementsPanel.svelte";
  import VoiceProfilesPanel from "./VoiceProfilesPanel.svelte";

  export let backendReady = false;
  export let nativeFileActions = false;

  let activeTab: "voice" | "speech" = "voice";
</script>

<main class="dashboard">
  <section class="card span-2 profile-tabs">
    <div>
      <p class="eyebrow">Profiles</p>
      <h2>Voice Profiles and Speech Replacements</h2>
      <p class="muted">Voice roles select synthesis bindings. Speech Replacements change spoken forms while preserving visible source text.</p>
    </div>
    <div role="tablist" aria-label="Profile type">
      <button role="tab" aria-selected={activeTab === "voice"} class:active={activeTab === "voice"} onclick={() => activeTab = "voice"}>Voice Profiles</button>
      <button role="tab" aria-selected={activeTab === "speech"} class:active={activeTab === "speech"} onclick={() => activeTab = "speech"}>Speech Replacements</button>
    </div>
  </section>

  <section class="card span-2">
    {#if activeTab === "voice"}
      <VoiceProfilesPanel {backendReady} {nativeFileActions} />
    {:else}
      <SpeechReplacementsPanel {backendReady} {nativeFileActions} />
    {/if}
  </section>
</main>

<style>
  .profile-tabs { display: grid; gap: 1rem; }
  .profile-tabs h2, .profile-tabs .muted { margin: 0; }
  .profile-tabs [role="tablist"] { display: flex; gap: 0.4rem; border-bottom: 1px solid #293247; }
  .profile-tabs button { background: transparent; color: #aeb8ca; border: 0; border-bottom: 2px solid transparent; padding: 0.55rem 0.8rem; }
  .profile-tabs button.active { color: #fff; border-color: #8e9df7; }
</style>
