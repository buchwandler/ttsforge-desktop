<script lang="ts">
  import type { RuntimeResponse } from "../lib/api";
  import type {
    BookInspection,
    EngineChoice,
    EngineOption,
    JobError,
    JobEvent,
    JobStatus,
    JobSummary,
    JsonValue,
    RuntimeStatus,
    SpacyModel,
    SpeechProfileChoice,
    TargetChoice,
    VoiceChoice
  } from "../lib/types";
  import type { ConversionReview } from "../lib/setup/conversion-workflow";
  import RuntimeCard from "./RuntimeCard.svelte";
  import BookPanel from "./BookPanel.svelte";
  import SetupPanel from "./SetupPanel.svelte";
  import PreflightReview from "./PreflightReview.svelte";
  import JobHistory from "./JobHistory.svelte";
  import ProgressPanel from "./ProgressPanel.svelte";

  export let runtime: RuntimeStatus | null = null;
  export let backendRuntime: RuntimeResponse | null = null;
  export let runtimeBusy = false;
  export let backendReady = false;
  export let locked = false;
  export let nativeFileActions = false;
  export let onInstallRuntime: () => void;
  export let onStartBackend: () => void;

  export let inspection: BookInspection | null = null;
  export let sourceBusy = false;
  export let workflowBusy = false;
  export let onInspectPath: (path: string) => Promise<void>;
  export let onUpload: (file: File) => Promise<void>;

  export let enabled = false;
  export let language = "";
  export let chapters = "";
  export let output = "";
  export let engine = "";
  export let target = "";
  export let voice = "";
  export let spacy = "";
  export let pauseTiming = "";
  export let speechProfile = "";
  export let engines: EngineChoice[] = [];
  export let targets: TargetChoice[] = [];
  export let voices: VoiceChoice[] = [];
  export let spacyModels: SpacyModel[] = [];
  export let engineOptions: EngineOption[] = [];
  export let engineOptionValues: Record<string, JsonValue> = {};
  export let speechProfiles: SpeechProfileChoice[] = [];
  export let previewUrl = "";
  export let previewBusy = false;
  export let spacyInstallBusy = false;
  export let onLanguage: (value: string) => void;
  export let onChapters: (value: string) => void;
  export let onOutput: (value: string) => void;
  export let onEngine: (value: string) => void;
  export let onTarget: (value: string) => void;
  export let onVoice: (value: string) => void;
  export let onSpacy: (value: string) => void;
  export let onPause: (value: string) => void;
  export let onSpeechProfile: (value: string) => void;
  export let onEngineOptions: (value: Record<string, JsonValue>) => void;
  export let onManageEngines: () => void;
  export let onPreviewVoice: () => void;
  export let onInstallSpacy: () => void;
  export let onPickOutput: () => void;

  export let conversionReview: ConversionReview | null = null;
  export let preflightConflict = false;
  export let canReview = false;
  export let onReview: () => void;
  export let onBackFromReview: () => void;
  export let onChooseOutput: () => void;
  export let onReplaceOutput: () => void;
  export let onConfirmConversion: () => void;

  export let job: JobStatus | null = null;
  export let history: JobSummary[] = [];
  export let selectedJobId: string | null = null;
  export let events: JobEvent[] = [];
  export let historyTruncated = false;
  export let reconnecting = false;
  export let cancelling = false;
  export let actionBusy = false;
  export let trackingMessage = "";
  export let trackingError: JobError | null = null;
  export let onSelectJob: (id: string) => void;
  export let onCancelJob: () => void;
  export let onRetryJob: () => void;
  export let onCopyOutput: () => void;
  export let onOpenOutput: (path: string) => void;
  export let canOpenOutput = true;
</script>

<main class="dashboard">
  <RuntimeCard
    status={runtime}
    {backendRuntime}
    busy={runtimeBusy}
    locked={locked}
    canRepair={false}
    canInstall={nativeFileActions}
    {backendReady}
    onInstall={onInstallRuntime}
    onStart={onStartBackend}
  />

  <BookPanel
    {inspection}
    busy={sourceBusy}
    enabled={backendReady && !workflowBusy}
    onPath={onInspectPath}
    {onUpload}
  />

  <div class="span-2">
    <SetupPanel
      {enabled}
      {nativeFileActions}
      {language}
      {chapters}
      {output}
      {engine}
      {target}
      {voice}
      {spacy}
      {pauseTiming}
      {speechProfile}
      {engineOptions}
      {engineOptionValues}
      {speechProfiles}
      {previewUrl}
      {previewBusy}
      {spacyInstallBusy}
      {engines}
      {targets}
      {voices}
      {spacyModels}
      onLanguage={onLanguage}
      onChapters={onChapters}
      onOutput={onOutput}
      onEngine={onEngine}
      onTarget={onTarget}
      onVoice={onVoice}
      onSpacy={onSpacy}
      onPause={onPause}
      onSpeechProfile={onSpeechProfile}
      onEngineOptions={onEngineOptions}
      onManageEngines={onManageEngines}
      onPreviewVoice={onPreviewVoice}
      onInstallSpacy={onInstallSpacy}
      onPickOutput={onPickOutput}
    />

    <div class="convert-row">
      <button class="primary convert" disabled={!canReview} onclick={onReview}>
        {workflowBusy ? "Preparing review…" : "Review audiobook"}
      </button>
      <span class="muted">
        TTSForge selects project and output defaults unless you choose an output path.
      </span>
    </div>
  </div>

  {#if conversionReview || preflightConflict}
    <div class="span-2">
      <PreflightReview
        preflight={conversionReview?.preflight || null}
        conflict={preflightConflict}
        busy={workflowBusy}
        onBack={onBackFromReview}
        onChooseOutput={onChooseOutput}
        onReplaceOutput={onReplaceOutput}
        onConfirm={onConfirmConversion}
      />
    </div>
  {/if}

  <div class="span-2">
    <JobHistory
      jobs={history}
      selectedId={selectedJobId}
      busy={actionBusy}
      onSelect={onSelectJob}
    />
  </div>

  <div class="span-2">
    <ProgressPanel
      {job}
      {events}
      {historyTruncated}
      {reconnecting}
      {cancelling}
      actionBusy={actionBusy || workflowBusy}
      {trackingMessage}
      {trackingError}
      onCancel={onCancelJob}
      onRetry={onRetryJob}
      {onCopyOutput}
      {onOpenOutput}
      {canOpenOutput}
    />
  </div>
</main>
