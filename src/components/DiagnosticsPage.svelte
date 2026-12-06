<script lang="ts">
  import type { RuntimeResponse, SystemResponse } from "../lib/api";
  import type { BackendInfo, RuntimeStatus } from "../lib/types";
  import type { DiagnosticLogInfo, NativeCapabilities } from "../lib/native";

  export let backend: BackendInfo | null = null;
  export let native: NativeCapabilities | null = null;
  export let system: SystemResponse | null = null;
  export let managedRuntime: RuntimeStatus | null = null;
  export let runtime: RuntimeResponse | null = null;
  export let logs: DiagnosticLogInfo | null = null;
  export let onRefresh: () => void;
  export let onOpenLogsFolder: (directory: string) => void;
  export let busy = false;

  function logStatus(exists: boolean, bytes: number | null): string {
    if (!exists) return "Not created";
    return bytes === null ? "Size unavailable" : `${bytes.toLocaleString()} bytes`;
  }
</script>

<section class="card" aria-labelledby="diagnostics-title">
  <div class="card-title-row">
    <div>
      <p class="eyebrow">Local backend</p>
      <h2 id="diagnostics-title">Diagnostics</h2>
    </div>
    <button class="secondary" type="button" disabled={busy} onclick={onRefresh}>
      {busy ? "Checking…" : "Refresh diagnostics"}
    </button>
  </div>
  {#if backend}
    <dl class="facts">
      <div><dt>Connection</dt><dd>{backend.baseUrl}</dd></div>
      <div><dt>API version</dt><dd>{system?.api_version ?? backend.apiVersion}</dd></div>
      <div><dt>TTSForge</dt><dd>{system?.ttsforge_version || "Unavailable"}</dd></div>
      <div><dt>Python</dt><dd>{system?.python_version || "Unavailable"}</dd></div>
    </dl>
  {:else}
    <p class="muted">The backend is not running. Managed runtime diagnostics remain available below.</p>
  {/if}

  {#if managedRuntime}
    <h3>Managed runtime</h3>
    <dl class="facts">
      <div><dt>Runtime directory</dt><dd>{managedRuntime.runtimeDir || "Unavailable"}</dd></div>
      <div><dt>Python</dt><dd>{managedRuntime.pythonVersion || "Missing"}</dd></div>
      <div><dt>TTSForge</dt><dd>{managedRuntime.ttsforgeVersion || "Missing"}</dd></div>
      <div><dt>Readio</dt><dd>{managedRuntime.readioVersion || "Missing"}</dd></div>
      <div><dt>FFmpeg</dt><dd>{managedRuntime.ffmpegAvailable ? "Available" : "Missing"}</dd></div>
      <div><dt>FFprobe</dt><dd>{managedRuntime.ffprobeAvailable ? "Available" : "Missing"}</dd></div>
    </dl>
  {/if}

  {#if runtime}
    <h3>Operational audio runtime</h3>
    <dl class="facts">
      <div>
        <dt>AudioExport</dt>
        <dd>{runtime.audio.audioexport.available ? "Available" : "Missing"}{runtime.audio.audioexport.version ? ` (${runtime.audio.audioexport.version})` : ""}</dd>
      </div>
      <div><dt>Backend FFmpeg</dt><dd>{runtime.audio.ffmpeg.available ? "Available" : "Missing"}</dd></div>
      <div><dt>FFmpeg path</dt><dd>{runtime.audio.ffmpeg.path || "Not resolved"}</dd></div>
      <div><dt>Backend FFprobe</dt><dd>{runtime.audio.ffprobe.available ? "Available" : "Missing"}</dd></div>
      <div><dt>FFprobe path</dt><dd>{runtime.audio.ffprobe.path || "Not resolved"}</dd></div>
    </dl>
    {#if managedRuntime?.ffmpegAvailable && !runtime.audio.ffmpeg.available}
      <p class="bad" role="status">Managed FFmpeg is installed, but the backend cannot resolve it on PATH.</p>
    {/if}
    {#if runtime.problems.length}
      <h3>Runtime problems</h3>
      <ul>
        {#each runtime.problems as problem (problem.code)}
          <li><strong>{problem.code}</strong>: {problem.message}</li>
        {/each}
      </ul>
    {/if}
  {/if}

  {#if system}
    <h3>Capabilities</h3>
    <ul>
      {#each Object.entries(system.capabilities) as [name, supported] (name)}
        <li>{name}: {supported ? "Available" : "Unavailable"}</li>
      {/each}
    </ul>
  {/if}

  {#if logs}
    <h3>Persistent logs</h3>
    <p class="muted">Log directory: {logs.directory}</p>
    <dl class="facts">
      <div><dt>Runtime log</dt><dd>{logs.runtimeLog} ({logStatus(logs.runtimeLogExists, logs.runtimeLogBytes)})</dd></div>
      <div><dt>Backend log</dt><dd>{logs.backendLog} ({logStatus(logs.backendLogExists, logs.backendLogBytes)})</dd></div>
    </dl>
    <button class="secondary" type="button" disabled={busy} onclick={() => onOpenLogsFolder(logs.directory)}>
      Open logs folder
    </button>
  {/if}

  {#if native}
    <h3>Desktop integrations</h3>
    <dl class="facts">
      <div><dt>Audio playback</dt><dd>{native.audioPlayback ? "Available" : native.audioError || "Unavailable"}</dd></div>
      <div><dt>Output devices</dt><dd>{native.outputDeviceSelection ? "Available" : "Unavailable"}</dd></div>
      <div><dt>Clipboard</dt><dd>{native.clipboardRead ? "Available" : native.clipboardError || "Unavailable"}</dd></div>
      <div><dt>Selection capture</dt><dd>{native.selectionCapture ? `${native.selectionBackend} available` : native.selectionError || "Unavailable"}</dd></div>
      <div><dt>Global shortcuts</dt><dd>{native.globalShortcuts ? "Available" : native.globalShortcutError || "Unavailable"}</dd></div>
      <div><dt>Autostart</dt><dd>{native.autostart ? "Available" : native.autostartError || "Unavailable"}</dd></div>
      <div><dt>Tray</dt><dd>{native.tray ? "Available" : native.trayError || "Unavailable"}</dd></div>
      <div><dt>Single instance</dt><dd>{native.singleInstance ? "Available" : native.singleInstanceError || "Unavailable"}</dd></div>
    </dl>
  {/if}
</section>

<style>
  .bad { color: #ffb2b2; }
</style>
