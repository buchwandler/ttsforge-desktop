<script lang="ts">
  import { onMount } from "svelte";
  import AudiobooksPage from "./components/AudiobooksPage.svelte";


  import SpeakPage from "./components/SpeakPage.svelte";
  import DocumentsPage from "./components/DocumentsPage.svelte";

  import JobHistory from "./components/JobHistory.svelte";
  import ProgressPanel from "./components/ProgressPanel.svelte";
  import {
  configureBackend,
  createJob,
  createNarration,
  createPreview,
  createResourceOperation,
  deleteNarration,
  ensureSpacy,
  getSystem,
  getSystemRuntime,
  getResourceOperation,
  importSource,
  inspectSource,
  listEngineOptions,
  listEngines,
  listEngineModels,
  listSpacy,
  listSpeechProfiles,
  listTargets,
  listVoices,
  preflightConversion,
  resolveSetup,
  TtsForgeApiError,
  type RuntimeResponse,
  type EngineModelResource,
  type ResourceOperation,
  type ResourceOperationRequest,
  type SystemResponse
} from "./lib/api";
  import {
    backendStatus,
    engineStatus,
    inTauri,
    installRuntime,
    isMockMode,
    mutateEngine,
    removeRuntime,
    runtimeStatus,
    startBackend,
    stopBackend
  } from "./lib/runtime";
  import type {
    BackendInfo,
    BookInspection,
    EngineAction,
    EngineChoice,
    EngineOption,
    EnginePackageStatus,
    ManagedPackageStatus,
    JobStatus,
    JsonValue,
    RuntimeStatus,
    SpacyModel,
    SpeechProfileChoice,
    TargetChoice,
    VoiceChoice
  } from "./lib/types";
  import {
    hasOutputConflict,
    prepareConversion,
    submitReviewedConversion,
    type ConversionReview
  } from "./lib/setup/conversion-workflow";
  import { isAbortError, LatestRequest } from "./lib/setup/latest-request";
  import { createJobTracker } from "./lib/jobs/tracker";
  import { isActiveJob } from "./lib/jobs/state";
  import {
    applyResolution,
    initialRequest,
    resetSetupField,
    setReplaceOutput,
    setSetupField,
    setupFromResolution,
    submissionFromSetup,
    type SetupState
  } from "./lib/setup/state";
  import {
    sourceInspection,
    sourcePath,
    type SelectedSource
  } from "./lib/source/state";
  import Navigation from "./components/Navigation.svelte";
  import LibraryPage from "./components/LibraryPage.svelte";
  import SettingsPage from "./components/SettingsPage.svelte";
  import ProfilesPage from "./components/ProfilesPage.svelte";
  import DiagnosticsPage from "./components/DiagnosticsPage.svelte";
  import RuntimeModelsPage from "./components/RuntimeModelsPage.svelte";
  import ActiveJobCloseDialog from "./components/ActiveJobCloseDialog.svelte";
  import { listen } from "@tauri-apps/api/event";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { openPath } from "@tauri-apps/plugin-opener";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import type { AppPage } from "./lib/navigation";
  import { createLibraryStore } from "./lib/library/store";
  import { readSettings, writeSettings, type StudioSettings } from "./lib/settings";
  import {
    configureGlobalShortcuts,
    diagnosticLogInfo,
    nativeCapabilities,
    type DiagnosticLogInfo,
    managedPackageStatus,
    updateManagedPackage,
    repairManagedPackage,
    updateManagedPackages,

    type NativeCapabilities
  } from "./lib/native";

  let runtime: RuntimeStatus | null = null;
  let runtimeBusy = false;
  let runtimePageLoading = false;
  let engineOperation = "";
  let engineOperationMessage = "";
  let engineNotice = "";
  let resourceLoading = false;
  let resourceBusyKey = "";
  let modelResources: EngineModelResource[] = [];
  let resourceOperations: ResourceOperation[] = [];
  let resourceInventoryErrors: string[] = [];
  let resourceOperationErrors: Record<string, string> = {};
  let resourceNotice = "";
  const resourcePollTimers = new Map<string, ReturnType<typeof setTimeout>>();
  const resourcePollControllers = new Map<string, AbortController>();
  let resourceInventoryGeneration = 0;
  let backendReady = false;
  let backendConnection: BackendInfo | null = null;
  let sourceBusy = false;
  let workflowBusy = false;
  let error = "";
  let inspection: BookInspection | null = null;
  let selectedSource: SelectedSource | null = null;
  let setup: SetupState | null = null;
  let conversionReview: ConversionReview | null = null;
  let preflightConflict = false;
  let engines: EngineChoice[] = [];
  let enginePackageStatuses: EnginePackageStatus[] = [];
  let managedPackageStatuses: ManagedPackageStatus[] = [];
  let packageLoading = false;
  let packageOperation = "";
  let packageMessage = "";
  let targets: TargetChoice[] = [];
  let voices: VoiceChoice[] = [];
  let spacyModels: SpacyModel[] = [];
  let activeJobId: string | null = null;
  let hasActiveJob = false;
  let job: JobStatus | null = null;
  const jobTracker = createJobTracker();
  const jobState = jobTracker.state;
  $: job = $jobState.job;
  $: activeJobId = job && isActiveJob(job.state)
    ? job.id
    : $jobState.history.find((item) => isActiveJob(item.state))?.id ?? null;
  $: hasActiveJob = activeJobId !== null;
  let currentPage: AppPage = "audiobooks";
  let nativeActionId = 0;
  let pendingNativeAction: { id: number; action: string; text: string | null; error: string | null } | null = null;
  let closePrompt = false;
  let closeBusy = false;
  let allowWindowClose = false;
  let closeRequestUnlisten: (() => void) | null = null;
  let settings: StudioSettings = readSettings();
  let nativeDiagnostics: NativeCapabilities | null = null;
  let diagnosticLogs: DiagnosticLogInfo | null = null;
  const libraryStore = createLibraryStore();
  const libraryState = libraryStore.state;
  let systemInfo: SystemResponse | null = null;
  let backendRuntime: RuntimeResponse | null = null;
  let engineOptions: EngineOption[] = [];
  let speechProfiles: SpeechProfileChoice[] = [];
  let previewUrl = "";
  let previewBusy = false;
  let spacyInstallBusy = false;
  let diagnosticsBusy = false;
  const engineOptionRequests = new LatestRequest();
  const speechProfileRequests = new LatestRequest();
  let languageTimer: ReturnType<typeof setTimeout> | null = null;

  let language = "";
  let chapters = "";
  let output = "";
  let engine = "";
  let target = "";
  let voice = "";
  let spacy = "";
  let pauseTiming = "";

  let speechProfile = "";
  let engineOptionValues: Record<string, JsonValue> = {};
  const setupRequests = new LatestRequest();
  const targetRequests = new LatestRequest();
  const voiceRequests = new LatestRequest();
  const spacyRequests = new LatestRequest();

  $: language = stringField("language");
  $: chapters = stringField("chapters");
  $: output = stringField("output");
  $: engine = stringField("engine");
  $: target = stringField("target");
  $: voice = stringField("voice");
  $: spacy = stringField("spacy");
  $: pauseTiming = stringField("pause_timing");
  $: speechProfile = stringField("speech_profile");
  $: engineOptionValues = (setup?.request.engine_options ?? {}) as Record<string, JsonValue>;

  function stringField(name: "language" | "chapters" | "output" | "engine" | "target" | "voice" | "spacy" | "pause_timing" | "speech_profile"): string {
    const value = setup?.fields[name].value;
    return typeof value === "string" ? value : "";
  }

  onMount(() => {
    let disposed = false;
    let nativeActionUnlisten: (() => void) | null = null;
    let instanceUnlisten: (() => void) | null = null;
    if (inTauri()) {
      void nativeCapabilities().then((status) => { nativeDiagnostics = status; });
      void configureGlobalShortcuts(settings.native.readSelectionShortcut, settings.native.stopSpeakingShortcut)
        .catch((reason) => { error = reason instanceof Error ? reason.message : String(reason); });
      void listen<{ action: string; text: string | null; error: string | null }>("ttsforge://native-action", ({ payload }) => {
        pendingNativeAction = { ...payload, id: ++nativeActionId };
        if (payload.action !== "stop-speaking") navigate("speak");
      }).then((unlisten) => { if (disposed) unlisten(); else nativeActionUnlisten = unlisten; });
      void listen<string>("ttsforge://open-command", ({ payload }) => navigate(payload as AppPage))
        .then((unlisten) => { if (disposed) unlisten(); else instanceUnlisten = unlisten; });
      void getCurrentWindow().onCloseRequested((event) => {
        if (allowWindowClose || !hasActiveJob) return;
        event.preventDefault();
        closePrompt = true;
      }).then((unlisten) => {
        if (disposed) unlisten();
        else closeRequestUnlisten = unlisten;
      }).catch((e) => {
        if (!disposed) error = e instanceof Error ? e.message : String(e);
      });
    }

    void (async () => {
      runtime = await runtimeStatus();
      if (import.meta.env.VITE_TTSFORGE_MOCK === "1") await connectBackend();
    })();

    return () => {
      disposed = true;
      nativeActionUnlisten?.();
      instanceUnlisten?.();
      closeRequestUnlisten?.();
      closeRequestUnlisten = null;
      if (languageTimer) clearTimeout(languageTimer);
      setupRequests.cancel();
      targetRequests.cancel();
      voiceRequests.cancel();
      spacyRequests.cancel();
      engineOptionRequests.cancel();
      speechProfileRequests.cancel();
      libraryStore.clear();
      if (previewUrl) URL.revokeObjectURL(previewUrl);
      for (const timer of resourcePollTimers.values()) clearTimeout(timer);
      for (const controller of resourcePollControllers.values()) controller.abort();
      jobTracker.dispose();
      stopBackend().catch(() => undefined);
    };
  });

  async function run(action: () => Promise<void>) {
    error = "";
    try {
      await action();
    } catch (e) {
      if (!isAbortError(e)) error = e instanceof Error ? e.message : String(e);
    }
  }

  async function installManagedRuntime() {
    await run(async () => {
      runtimeBusy = true;
      backendReady = false;
      backendConnection = null;
      systemInfo = null;
      backendRuntime = null;
      try {
        runtime = await installRuntime();
      } finally {
        try {
          await refreshRuntimeWorkspace();
        } finally {
          runtimeBusy = false;
        }
      }
    });
  }


  async function removeManagedRuntime(resetEngineChoices: boolean) {
    await run(async () => {
      runtimeBusy = true;
      backendReady = false;
      backendConnection = null;
      systemInfo = null;
      backendRuntime = null;
      try {
        runtime = await removeRuntime(resetEngineChoices);
      } finally {
        try {
          await refreshRuntimeWorkspace();
        } finally {
          runtimeBusy = false;
        }
      }
    });
  }

  async function connectBackend() {
    await run(async () => {
      runtimeBusy = true;
      try {
        await refreshBackendContext(await startBackend());
      } finally {
        runtimeBusy = false;
      }
    });
  }

  async function refreshBackendContext(info: BackendInfo) {
    backendReady = false;
    configureBackend(info);
    backendConnection = info;
    const [system, runtimeDetails, availableEngines] = await Promise.all([
      getSystem(),
      getSystemRuntime(),
      listEngines()
    ]);
    systemInfo = system;
    backendRuntime = runtimeDetails;
    engines = availableEngines;
    backendReady = true;
    await refreshResourceInventory();
    await jobTracker.refreshHistory();
    if (settings.libraryRoot) await libraryStore.load(settings.libraryRoot);
    if (settings.speechProfilesDirectory) await refreshSpeechProfiles();
  }

  function resourceKey(resource: Pick<EngineModelResource, "engine" | "target" | "quality">): string {
    return `${resource.engine}:${resource.target}:${resource.quality ?? ""}`;
  }

  function saveResourceOperation(operation: ResourceOperation) {
    const existing = resourceOperations.findIndex((item) => item.id === operation.id);
    resourceOperations = existing < 0
      ? [...resourceOperations, operation]
      : resourceOperations.map((item) => item.id === operation.id ? operation : item);
  }

  async function refreshResourceInventory() {
    const generation = ++resourceInventoryGeneration;
    resourceNotice = "";
    if (!backendReady || engines.length === 0) {
      modelResources = [];
      resourceInventoryErrors = [];
      resourceLoading = false;
      return;
    }

    resourceLoading = true;
    const results = await Promise.allSettled(
      engines.map((engine) => listEngineModels({ engine: engine.id, refresh: true }))
    );
    if (generation !== resourceInventoryGeneration) return;

    modelResources = results.flatMap((result) => result.status === "fulfilled" ? result.value : []);
    resourceInventoryErrors = results.flatMap((result, index) =>
      result.status === "rejected"
        ? [`${engines[index].id}: ${result.reason instanceof Error ? result.reason.message : String(result.reason)}`]
        : []
    );
    resourceLoading = false;
  }

  async function pollResourceOperation(operationId: string) {
    const timer = resourcePollTimers.get(operationId);
    if (timer) clearTimeout(timer);
    resourcePollTimers.delete(operationId);
    resourcePollControllers.get(operationId)?.abort();
    const controller = new AbortController();
    resourcePollControllers.set(operationId, controller);
    delete resourceOperationErrors[operationId];
    resourceOperationErrors = { ...resourceOperationErrors };

    try {
      const operation = await getResourceOperation(operationId, controller.signal);
      if (controller.signal.aborted) {
        if (resourcePollControllers.get(operationId) === controller) resourcePollControllers.delete(operationId);
        return;
      }
      if (resourcePollControllers.get(operationId) === controller) resourcePollControllers.delete(operationId);
      saveResourceOperation(operation);
      if (operation.state === "queued" || operation.state === "running") {
        const timer = setTimeout(() => void pollResourceOperation(operationId), 1500);
        resourcePollTimers.set(operationId, timer);
      } else {
        await refreshRuntimeWorkspace();
      }
    } catch (e) {
      if (resourcePollControllers.get(operationId) === controller) resourcePollControllers.delete(operationId);
      if (!controller.signal.aborted && !isAbortError(e)) {
        if (e instanceof TtsForgeApiError && e.status === 404) {
          resourceOperations = resourceOperations.filter((operation) => operation.id !== operationId);
          delete resourceOperationErrors[operationId];
          resourceOperationErrors = { ...resourceOperationErrors };
          await refreshRuntimePage();
          resourceNotice = "The provider no longer has this operation record. Inventory was refreshed; no completion state was inferred.";
        } else {
          resourceOperationErrors = {
            ...resourceOperationErrors,
            [operationId]: e instanceof Error ? e.message : String(e)
          };
        }
      }
    }
  }

  async function manageModelResource(
    resource: EngineModelResource,
    action: ResourceOperationRequest["action"]
  ) {
    if (resourceBusyKey) return;
    const key = resourceKey(resource);
    await run(async () => {
      resourceBusyKey = key;
      resourceNotice = "";
      try {
        const operation = await createResourceOperation({
          action,
          engine: resource.engine,
          target: resource.target,
          quality: resource.quality,
          force: false
        });
        saveResourceOperation(operation);
        if (operation.state === "queued" || operation.state === "running") {
          void pollResourceOperation(operation.id);
        } else {
          await refreshRuntimeWorkspace();
        }
      } finally {
        resourceBusyKey = "";
      }
    });
  }

  function refreshResourceOperation(operationId: string) {
    void pollResourceOperation(operationId);
  }

  async function refreshRuntimeWorkspace() {
    runtimePageLoading = true;
    packageLoading = inTauri();
    try {
      const [nextRuntime, packageStatuses] = await Promise.all([
        runtimeStatus(),
        engineStatus()
      ]);
      runtime = nextRuntime;
      enginePackageStatuses = packageStatuses;
      if (inTauri() && nextRuntime.installed) {
        try {
          managedPackageStatuses = await managedPackageStatus();
          packageMessage = "";
        } catch (reason) {
          managedPackageStatuses = [];
          packageMessage = reason instanceof Error ? reason.message : String(reason);
        }
      } else {
        managedPackageStatuses = [];
      }

      if (inTauri()) {
        const info = await backendStatus();
        if (info) {
          await refreshBackendContext(info);
        } else {
          backendReady = false;
          backendConnection = null;
          systemInfo = null;
          backendRuntime = null;
          await refreshResourceInventory();
        }
      } else if (backendReady && backendConnection) {
        await refreshBackendContext(backendConnection);
      }
    } finally {
      runtimePageLoading = false;
      packageLoading = false;
    }
  }

  async function refreshRuntimePage() {
    await run(refreshRuntimeWorkspace);
  }

  async function managePythonPackage(packageId: string | null, action: "update" | "repair" | "all") {
    await run(async () => {
      runtimeBusy = true;
      packageOperation = action === "all" ? "all" : `${packageId}:${action}`;
      packageMessage = "";
      try {
        if (action === "all") {
          managedPackageStatuses = await updateManagedPackages();
        } else if (action === "repair") {
          managedPackageStatuses = await repairManagedPackage(packageId!);
        } else {
          managedPackageStatuses = await updateManagedPackage(packageId!);
        }
        await refreshRuntimeWorkspace();
        packageMessage = action === "all"
          ? "Supported Python libraries were updated and verified."
          : `${managedPackageStatuses.find((item) => item.id === packageId)?.label ?? packageId} was ${action === "repair" ? "repaired" : "updated"} and verified.`;
      } finally {
        runtimeBusy = false;
        packageOperation = "";
      }
    });
  }

  async function manageEngine(engineId: string, action: EngineAction) {
    const engineLabel = enginePackageStatuses.find((item) => item.engineId === engineId)?.label ?? engineId;
    const actionLabels: Record<EngineAction, string> = {
      install: "Installing",
      update: "Updating",
      repair: "Repairing",
      remove: "Uninstalling"
    };
    await run(async () => {
      runtimeBusy = true;
      engineOperation = `${engineId}:${action}`;
      engineOperationMessage = `${actionLabels[action]} ${engineLabel} and refreshing runtime health.`;
      engineNotice = "";
      try {
        const result = await mutateEngine(engineId, action);
        enginePackageStatuses = enginePackageStatuses.map((item) =>
          item.engineId === engineId ? result.status : item
        );
        await refreshRuntimeWorkspace();
        engineNotice = result.message || `${engineLabel} package operation completed. Runtime, backend, and engine status were refreshed.`;
      } finally {
        runtimeBusy = false;
        engineOperation = "";
        engineOperationMessage = "";
      }
    });
  }

  async function applySource(source: SelectedSource) {
    selectedSource = source;
    inspection = sourceInspection(source);
    setup = null;
    conversionReview = null;
    preflightConflict = false;

    targets = [];
    voices = [];
    spacyModels = [];
    engineOptions = [];
    if (previewUrl) URL.revokeObjectURL(previewUrl);
    previewUrl = "";
    setupRequests.cancel();
    targetRequests.cancel();
    voiceRequests.cancel();
    spacyRequests.cancel();
    engineOptionRequests.cancel();
    speechProfileRequests.cancel();

    const ticket = setupRequests.begin();
    const submission = {
      request: initialRequest(sourcePath(source)),
      explicit_fields: []
    };
    const [availableEngines, resolution] = await Promise.all([
      listEngines(ticket.signal),
      resolveSetup(submission, ticket.signal)
    ]);
    if (!setupRequests.isCurrent(ticket.generation)) return;

    engines = availableEngines;
    inspection = resolution.inspection;
    setup = setupFromResolution(resolution);
    await Promise.all([refreshTargets(), refreshSpacy(), refreshEngineOptions()]);
  }

  async function inspectPath(path: string) {
    await run(async () => {
      sourceBusy = true;
      try {
        const value = await inspectSource(path);
        await applySource({ kind: "desktop-path", path, inspection: value });
      } finally {
        sourceBusy = false;
      }
    });
  }

  async function upload(file: File) {
    await run(async () => {
      sourceBusy = true;
      try {
        const imported = await importSource(file);
        await applySource({ kind: "upload", imported });
      } finally {
        sourceBusy = false;
      }
    });
  }

  async function resolveCurrentSetup() {
    if (!setup) return;
    const ticket = setupRequests.begin();
    const resolution = await resolveSetup(submissionFromSetup(setup), ticket.signal);
    if (!setupRequests.isCurrent(ticket.generation) || !setup) return;
    setup = applyResolution(setup, resolution);
    inspection = resolution.inspection;
  }

  async function refreshTargets() {
    const ticket = targetRequests.begin();
    targets = [];
    voices = [];
    const currentEngine = stringField("engine");
    const currentLanguage = stringField("language");
    const currentTarget = stringField("target");
    if (!currentEngine || !currentLanguage) return;

    try {
      const result = await listTargets(currentEngine, currentLanguage, ticket.signal);
      if (!targetRequests.isCurrent(ticket.generation)) return;
      targets = result;
      if (currentTarget) await refreshVoices();
    } catch (e) {
      if (!isAbortError(e)) throw e;
    }
  }

  async function refreshVoices() {
    const ticket = voiceRequests.begin();
    voices = [];
    const currentEngine = stringField("engine");
    const currentTarget = stringField("target");
    const currentLanguage = stringField("language");
    if (!currentEngine || !currentTarget || !currentLanguage) return;

    try {
      const result = await listVoices(currentEngine, currentTarget, currentLanguage, ticket.signal);
      if (voiceRequests.isCurrent(ticket.generation)) voices = result;
    } catch (e) {
      if (!isAbortError(e)) throw e;
    }
  }

  async function refreshSpacy() {
    const ticket = spacyRequests.begin();
    spacyModels = [];
    const currentLanguage = stringField("language");
    if (!currentLanguage) return;

    try {
      const result = await listSpacy(currentLanguage, ticket.signal);
      if (spacyRequests.isCurrent(ticket.generation)) spacyModels = result;
    } catch (e) {
      if (!isAbortError(e)) throw e;
    }
  }


  async function refreshEngineOptions() {
    const ticket = engineOptionRequests.begin();
    engineOptions = [];
    const currentEngine = stringField("engine");
    const currentTarget = stringField("target");
    if (!currentEngine || !currentTarget) return;
    try {
      const result = await listEngineOptions(currentEngine, currentTarget, ticket.signal);
      if (engineOptionRequests.isCurrent(ticket.generation)) engineOptions = result;
    } catch (e) {
      if (!isAbortError(e)) throw e;
    }
  }

  async function refreshSpeechProfiles() {
    const ticket = speechProfileRequests.begin();
    speechProfiles = [];
    if (!settings.speechProfilesDirectory) return;
    try {
      const result = await listSpeechProfiles(settings.speechProfilesDirectory, ticket.signal);
      if (speechProfileRequests.isCurrent(ticket.generation)) speechProfiles = result.profiles;
    } catch (e) {
      if (!isAbortError(e)) throw e;
    }
  }

  function languageChanged(value: string) {
    if (!setup) return;
    clearPreview();
    setup = resetSetupField(setSetupField(setup, "language", value), "target");
    conversionReview = null;
    setup = resetSetupField(setup, "engine_options");
    preflightConflict = false;
    setup = resetSetupField(setup, "voice");
    targets = [];
    voices = [];
    targetRequests.cancel();
    voiceRequests.cancel();
    spacyRequests.cancel();
    if (languageTimer) clearTimeout(languageTimer);
    languageTimer = setTimeout(() => {
      void run(async () => {
        await resolveCurrentSetup();
        await Promise.all([refreshTargets(), refreshSpacy(), refreshEngineOptions()]);
      });
    }, 250);
  }

  async function engineChanged(value: string) {
    clearPreview();
    if (!setup) return;
    setup = resetSetupField(setSetupField(setup, "engine", value), "target");
    setup = resetSetupField(setup, "engine_options");
    conversionReview = null;
    preflightConflict = false;
    targetRequests.cancel();
    voiceRequests.cancel();
    if (languageTimer) clearTimeout(languageTimer);
    setup = resetSetupField(setup, "voice");
    await run(async () => {
      await resolveCurrentSetup();
      await Promise.all([refreshTargets(), refreshEngineOptions()]);
    });
  }

  async function targetChanged(value: string) {
    clearPreview();
    if (!setup) return;
    setup = resetSetupField(setSetupField(setup, "target", value), "voice");
    setup = resetSetupField(setup, "engine_options");
    conversionReview = null;
    preflightConflict = false;
    voiceRequests.cancel();
    await run(async () => {
      await resolveCurrentSetup();
      await Promise.all([refreshVoices(), refreshEngineOptions()]);
    });
  }

  function outputChanged(value: string) {
    if (!setup) return;
    setup = setReplaceOutput(setSetupField(setup, "output", value || null), false);
    conversionReview = null;
    preflightConflict = false;
  }

  function clearPreview() {
    if (previewUrl) URL.revokeObjectURL(previewUrl);
    previewUrl = "";
  }

  function updateField<Name extends "chapters" | "voice" | "spacy" | "pause_timing">(
    name: Name,
    value: string
  ) {
    if (!setup) return;
    if (name === "voice") clearPreview();
    setup = setSetupField(setup, name, value as SetupState["request"][Name]);
    conversionReview = null;
    preflightConflict = false;
  }

  function updateSpeechProfile(value: string) {
    if (!setup) return;
    setup = setSetupField(setup, "speech_profile", value || null);
    conversionReview = null;
    preflightConflict = false;
  }

  function updateEngineOptions(value: Record<string, JsonValue>) {
    if (!setup) return;
    setup = setSetupField(setup, "engine_options", value);
    conversionReview = null;
    preflightConflict = false;
  }

  async function reviewConversion() {
    const currentSetup = setup;
    if (!currentSetup || workflowBusy) return;
    await run(async () => {
      workflowBusy = true;
      conversionReview = null;
      preflightConflict = false;
      try {
        const review = await prepareConversion(
          submissionFromSetup(currentSetup),
          resolveSetup,
          preflightConversion
        );
        setup = applyResolution(setup ?? currentSetup, review.resolution);
        conversionReview = review;
        preflightConflict = hasOutputConflict(review);
      } catch (e) {
        if (e instanceof TtsForgeApiError && e.code === "output_exists") {
          preflightConflict = true;
          return;
        }
        throw e;
      } finally {
        workflowBusy = false;
      }
    });
  }
  async function replaceExistingOutput() {
    if (!setup || workflowBusy) return;
    setup = setReplaceOutput(setup, true);
    await reviewConversion();
  }

  function chooseAnotherOutput() {
    if (setup) setup = setReplaceOutput(setup, false);
    conversionReview = null;
    preflightConflict = false;
  }

  function closeReview() {
    conversionReview = null;
    preflightConflict = false;
    if (setup) setup = setReplaceOutput(setup, false);
  }

  async function confirmConversion() {
    if (!conversionReview || workflowBusy) return;
    const review = conversionReview;
    await run(async () => {
      workflowBusy = true;
      try {
        const created = await submitReviewedConversion(review, true, createJob);
        if (!created) return;
        jobTracker.adopt(created);
        conversionReview = null;
        preflightConflict = false;
        await jobTracker.refreshHistory(created.id);
      } finally {
        workflowBusy = false;
      }
    });
  }

  function selectJobFromHistory(id: string) {
    void run(() => jobTracker.select(id));
  }

  async function cancelActiveJob() {
    await run(() => jobTracker.cancel());
  }





  async function adoptDocumentJob(created: JobStatus): Promise<void> {
    jobTracker.adopt(created);
    await jobTracker.refreshHistory(created.id);
  }

  function keepWindowOpen() {
    closePrompt = false;
  }

  async function minimizeToTray() {
    if (!inTauri()) return;
    await run(async () => {
      await getCurrentWindow().hide();
      closePrompt = false;
    });
  }

  async function cancelJobAndQuit() {
    if (closeBusy || !inTauri()) return;
    closeBusy = true;
    try {
      if (activeJobId) {
        try {
          if ($jobState.selectedJobId !== activeJobId) await jobTracker.select(activeJobId);
          await jobTracker.cancel();
        } catch {
          // Backend shutdown below is the fallback when the cancel request cannot reach the job.
        }
      }
      try {
        await stopBackend();
      } catch {
        // Closing the app still triggers Rust-side backend cleanup.
      }
      allowWindowClose = true;
      await getCurrentWindow().close();
    } catch (e) {
      allowWindowClose = false;
      error = e instanceof Error ? e.message : String(e);
    } finally {
      closeBusy = false;
    }
  }

  async function retryFailedJob() {
    await run(() => jobTracker.retry());
  }

  async function copyCompletedOutput() {
    const path = job?.result?.output || job?.output;
    if (!path) return;
    await run(async () => navigator.clipboard.writeText(path));
  }


  async function previewSelectedVoice() {
    const currentSetup = setup;
    const currentEngine = stringField("engine");
    const currentTarget = stringField("target");
    const currentVoice = stringField("voice");
    if (!currentSetup || !currentEngine || !currentTarget || !currentVoice) return;
    await run(async () => {
      previewBusy = true;
      let narrationId = "";
      try {
        const narration = await createNarration({
          project: currentSetup.project,
          display_name: "TTSForge voice preview",
          engine: currentEngine,
          target: currentTarget,
          voice: currentVoice,
          engine_options: currentSetup.request.engine_options ?? {},
          speed: currentSetup.request.speed ?? null
        });
        narrationId = narration.id;
        const audio = await createPreview({
          project: currentSetup.project,
          narration_id: narration.id,
          text: "This is a short preview of the selected narration voice."
        });
        clearPreview();
        previewUrl = URL.createObjectURL(audio);
      } finally {
        try {
          if (narrationId) await deleteNarration(currentSetup.project, narrationId);
        } finally {
          previewBusy = false;
        }
      }
    });
  }

  async function installSelectedSpacyModel() {
    const currentLanguage = stringField("language");
    const model = spacyModels.find((item) => item.tier === stringField("spacy"));
    if (!currentLanguage || !model) return;
    if (!["sm", "md", "lg", "trf"].includes(model.tier)) return;
    const tier = model.tier as "sm" | "md" | "lg" | "trf";
    await run(async () => {
      spacyInstallBusy = true;
      try {
        const installed = await ensureSpacy({ language: currentLanguage, tier, offline: false });
        spacyModels = [...spacyModels.filter((item) => item.tier !== installed.tier), installed];
      } finally {
        spacyInstallBusy = false;
      }
    });
  }

  function updateSettings(patch: Partial<StudioSettings>) {
    settings = { ...settings, ...patch };
    writeSettings(settings);
  }

  async function chooseDirectory(): Promise<string | null> {
    if (!inTauri()) throw new Error("Native folder selection is available in the TTSForge desktop app.");
    const selected = await open({ directory: true, multiple: false });
    return typeof selected === "string" ? selected : null;
  }

  async function browseLibrary() {
    await run(async () => {
      const root = await chooseDirectory();
      if (!root) return;
      updateSettings({ libraryRoot: root });
      await libraryStore.load(root);
    });
  }

  async function refreshLibrary() {
    if (!backendReady || !settings.libraryRoot) return;
    await run(() => libraryStore.load(settings.libraryRoot));
  }

  async function browseOutputDirectory() {
    await run(async () => {
      const directory = await chooseDirectory();
      if (directory) updateSettings({ defaultOutputDirectory: directory });
    });
  }

  async function browseSpeechProfilesDirectory() {
    await run(async () => {
      const directory = await chooseDirectory();
      if (!directory) return;
      updateSettings({ speechProfilesDirectory: directory });
      if (backendReady) await refreshSpeechProfiles();
    });
  }

  async function pickOutputPath() {
    await run(async () => {
      if (!inTauri()) throw new Error("Native output selection is available in the TTSForge desktop app.");
      const filename = (inspection?.title || "Audiobook").replace(/[\\/]/g, "-");
      const defaultPath = settings.defaultOutputDirectory
        ? `${settings.defaultOutputDirectory}/${filename}.m4b`
        : `${filename}.m4b`;
      const path = await save({
        defaultPath,
        filters: [{ name: "Audiobook", extensions: ["m4b", "mp3", "opus"] }]
      });
      if (path) outputChanged(path);
    });
  }

  async function openOutput(path: string) {
    await run(async () => {
      if (!inTauri()) throw new Error("Opening local outputs is available in the TTSForge desktop app.");
      await openPath(path);
    });
  }

  async function selectLibraryProject(project: import("./lib/types").ProjectSummary) {
    await run(() => libraryStore.select(project.project_id));
  }

  async function saveProjectMetadata(metadata: import("./lib/types").AudiobookMetadata) {
    await run(() => libraryStore.saveMetadata(metadata));
  }

  async function saveProjectChapters(selection: string) {
    await run(() => libraryStore.saveChapters(selection));
  }

  async function runProjectQc() {
    await run(() => libraryStore.runQc());
  }

  async function refreshDiagnostics() {
    await run(async () => {
      diagnosticsBusy = true;
      try {
        const [nativeStatus, logInfo] = await Promise.all([nativeCapabilities(), diagnosticLogInfo()]);
        nativeDiagnostics = nativeStatus;
        diagnosticLogs = logInfo;
        if (backendReady) {
          const [system, runtimeDetails] = await Promise.all([getSystem(), getSystemRuntime()]);
          systemInfo = system;
          backendRuntime = runtimeDetails;
        }
      } finally {
        diagnosticsBusy = false;
      }
    });
  }

  async function openDiagnosticLogs(directory: string) {
    await run(() => openPath(directory));
  }

  function navigate(page: AppPage) {
    currentPage = page;
    if (page === "library") void refreshLibrary();
    if (page === "diagnostics") void refreshDiagnostics();
    if (page === "runtime") void refreshRuntimePage();
    if (page === "audiobooks") void run(async () => {
      if (settings.speechProfilesDirectory) await refreshSpeechProfiles();
      engines = backendReady ? await listEngines() : [];
    });
    if (page === "jobs") void run(() => jobTracker.refreshHistory());
  }

  $: canReview =
    backendReady &&
    !!inspection &&
    !!selectedSource &&
    !!setup &&
    !workflowBusy &&
    !sourceBusy &&
    !["queued", "preparing", "running"].includes(job?.state || "");
</script>

<svelte:head>
  <title>TTSForge | Local Speech Studio</title>
</svelte:head>

<div class="shell">
  <header class="hero">
    <div>
      <p class="brand">TTSForge</p>
      <p class="product-descriptor">Local Speech Studio</p>
      <h1>Build an audiobook locally.</h1>
      <p class="hero-copy">
        Configure TTSForge visually while keeping conversion, models and source files on this machine.
      </p>
    </div>
    <span class="mvp-badge">Desktop</span>
  </header>


  <Navigation active={currentPage} onNavigate={navigate} />

  {#if error}
    <div class="global-error" role="alert" aria-live="assertive">
      <span>{error}</span>
      <button aria-label="dismiss error" onclick={() => (error = "")}>×</button>
    </div>
  {/if}

  {#if currentPage === "audiobooks"}
    <AudiobooksPage
      backendReady={backendReady}
      nativeFileActions={inTauri()}
      {inspection}
      sourceBusy={sourceBusy}
      workflowBusy={workflowBusy}
      onInspectPath={inspectPath}
      onUpload={upload}
      enabled={!!setup && !workflowBusy && !sourceBusy}
      {language}
      {chapters}
      {output}
      {engine}
      {target}
      {voice}
      {spacy}
      pauseTiming={pauseTiming}
      {speechProfile}
      {engines}
      {targets}
      {voices}
      {spacyModels}
      engineOptions={engineOptions}
      engineOptionValues={engineOptionValues}
      {speechProfiles}
      {previewUrl}
      {previewBusy}
      {spacyInstallBusy}
      onLanguage={languageChanged}
      onChapters={(value) => updateField("chapters", value)}
      onOutput={outputChanged}
      onEngine={engineChanged}
      onTarget={targetChanged}
      onVoice={(value) => updateField("voice", value)}
      onSpacy={(value) => updateField("spacy", value)}
      onPause={(value) => updateField("pause_timing", value)}
      onSpeechProfile={updateSpeechProfile}
      onEngineOptions={updateEngineOptions}
      onManageEngines={() => navigate("runtime")}
      onPreviewVoice={previewSelectedVoice}
      onInstallSpacy={installSelectedSpacyModel}
      onPickOutput={pickOutputPath}
      {conversionReview}
      {preflightConflict}
      {canReview}
      onReview={reviewConversion}
      onBackFromReview={closeReview}
      onChooseOutput={chooseAnotherOutput}
      onReplaceOutput={replaceExistingOutput}
      onConfirmConversion={confirmConversion}
      {job}
      history={$jobState.history}
      selectedJobId={$jobState.selectedJobId}
      events={$jobState.events}
      historyTruncated={$jobState.historyTruncated}
      reconnecting={$jobState.reconnecting}
      cancelling={$jobState.cancelling}
      actionBusy={$jobState.actionBusy}
      trackingMessage={$jobState.trackingMessage}
      trackingError={$jobState.trackingError}
      onSelectJob={selectJobFromHistory}
      onCancelJob={cancelActiveJob}
      onRetryJob={retryFailedJob}
      onCopyOutput={copyCompletedOutput}
      onOpenOutput={openOutput}
      canOpenOutput={inTauri()}
    />


  {:else if currentPage === "documents"}
    <DocumentsPage
      backendReady={backendReady}
      nativeFileActions={inTauri()}
      defaultOutputDirectory={settings.defaultOutputDirectory}
      onOpenAudiobooks={(path) => { navigate("audiobooks"); void inspectPath(path); }}
      onJobSubmitted={adoptDocumentJob}
    />
  {:else if currentPage === "profiles"}
    <ProfilesPage backendReady={backendReady} nativeFileActions={inTauri()} />
  {:else if currentPage === "speak"}
    <SpeakPage
      backendReady={backendReady}
      nativeAction={pendingNativeAction}
      nativeFileActions={inTauri()}
      preferences={settings.speak}
      onPreferencesChange={(speak) => updateSettings({ speak })}
    />

  {:else if currentPage === "library"}
    <LibraryPage
      root={$libraryState.root || settings.libraryRoot}
      nativeFileActions={inTauri()}
      projects={$libraryState.projects}
      selectedProject={$libraryState.selectedProject}
      chapters={$libraryState.chapters}
      metadata={$libraryState.metadata}
      qc={$libraryState.qc}
      busy={$libraryState.busy}
      onRoot={(value) => updateSettings({ libraryRoot: value })}
      onBrowseRoot={browseLibrary}
      onRefresh={refreshLibrary}
      onSelectProject={selectLibraryProject}
      onSaveMetadata={saveProjectMetadata}
      onSaveChapters={saveProjectChapters}
      onRunQc={runProjectQc}
      onOpenOutput={openOutput}
    />
  {:else if currentPage === "settings"}
    <SettingsPage
      nativeFileActions={inTauri()}
      nativePreferences={settings.native}
      onNativePreferences={(native) => updateSettings({ native })}
      libraryRoot={settings.libraryRoot}
      defaultOutputDirectory={settings.defaultOutputDirectory}
      speechProfilesDirectory={settings.speechProfilesDirectory}
      onLibraryRoot={(value) => updateSettings({ libraryRoot: value })}
      onDefaultOutputDirectory={(value) => updateSettings({ defaultOutputDirectory: value })}
      onSpeechProfilesDirectory={(value) => updateSettings({ speechProfilesDirectory: value })}
      onBrowseLibrary={browseLibrary}
      onBrowseOutput={browseOutputDirectory}
      onBrowseSpeechProfiles={browseSpeechProfilesDirectory}
    />
  {:else if currentPage === "diagnostics"}
    <DiagnosticsPage
      backend={backendConnection}
      native={nativeDiagnostics}
      system={systemInfo}
      managedRuntime={runtime}
      runtime={backendRuntime}
      logs={diagnosticLogs}
      busy={diagnosticsBusy}
      onRefresh={refreshDiagnostics}
      onOpenLogsFolder={openDiagnosticLogs}
    />
  {:else if currentPage === "runtime"}
    <RuntimeModelsPage
      {runtime}
      runtimeDetails={backendRuntime}
      engines={enginePackageStatuses}
      managedPackages={managedPackageStatuses}
      packageLoading={packageLoading}
      packageOperation={packageOperation}
      packageMessage={packageMessage}
      resources={modelResources}
      resourceOperations={resourceOperations}
      resourceInventoryErrors={resourceInventoryErrors}
      resourceNotice={resourceNotice}
      resourceOperationErrors={resourceOperationErrors}
      resourceLoading={resourceLoading}
      resourceBusyKey={resourceBusyKey}
      busy={runtimeBusy}
      refreshing={runtimePageLoading}
      {backendReady}
      locked={hasActiveJob}
      nativeDesktop={inTauri()}
      mockMode={isMockMode()}
      operation={engineOperation}
      operationMessage={engineOperationMessage}
      notice={engineNotice}
      onInstallRuntime={installManagedRuntime}
      onRemoveRuntime={removeManagedRuntime}
      onStartBackend={connectBackend}
      onEngineAction={manageEngine}
      onPackageUpdate={(packageId) => managePythonPackage(packageId, "update")}
      onPackageRepair={(packageId) => managePythonPackage(packageId, "repair")}
      onPackageUpdateAll={() => managePythonPackage(null, "all")}
      onResourceAction={manageModelResource}
      onPollResourceOperation={refreshResourceOperation}
      onRefresh={refreshRuntimePage}
    />
  {:else if currentPage === "jobs"}
    <main class="dashboard">
      <div class="span-2">
        <JobHistory jobs={$jobState.history} selectedId={$jobState.selectedJobId} busy={$jobState.actionBusy} onSelect={selectJobFromHistory} />
      </div>
      <div class="span-2">
        <ProgressPanel
          {job}
          events={$jobState.events}
          historyTruncated={$jobState.historyTruncated}
          reconnecting={$jobState.reconnecting}
          cancelling={$jobState.cancelling}
          actionBusy={$jobState.actionBusy || workflowBusy}
          trackingMessage={$jobState.trackingMessage}
          trackingError={$jobState.trackingError}
          onCancel={cancelActiveJob}
          onRetry={retryFailedJob}
          onCopyOutput={copyCompletedOutput}
          onOpenOutput={openOutput}
          canOpenOutput={inTauri()}
        />
      </div>
    </main>
  {/if}

  <ActiveJobCloseDialog
    open={closePrompt}
    busy={closeBusy}
    onContinue={minimizeToTray}
    onCancelAndQuit={cancelJobAndQuit}
    onKeepOpen={keepWindowOpen}
  />

  <footer>
    CLI remains available: <code>ttsforge convert book.epub</code>
  </footer>
</div>
