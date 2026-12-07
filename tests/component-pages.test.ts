import { render } from "svelte/server";
import { describe, expect, it, vi } from "vitest";
import LibraryPage from "../src/components/LibraryPage.svelte";
import ActiveJobCloseDialog from "../src/components/ActiveJobCloseDialog.svelte";
import Navigation from "../src/components/Navigation.svelte";
import SetupPanel from "../src/components/SetupPanel.svelte";

import CastBuilder from "../src/components/CastBuilder.svelte";
import ProfilesPage from "../src/components/ProfilesPage.svelte";
import SpeechReplacementsPanel from "../src/components/SpeechReplacementsPanel.svelte";
import DocumentsPage from "../src/components/DocumentsPage.svelte";
import DiagnosticsPage from "../src/components/DiagnosticsPage.svelte";
import VoiceSelector from "../src/components/VoiceSelector.svelte";
import SpacyRecoveryPanel from "../src/components/SpacyRecoveryPanel.svelte";
import CorePythonLibraries from "../src/components/CorePythonLibraries.svelte";
import MimoCredentialSettings from "../src/components/MimoCredentialSettings.svelte";
import { mockDesktopRuntimeStatus } from "../src/lib/mock";
import type { RuntimeResponse } from "../src/lib/api";
import JobHistory from "../src/components/JobHistory.svelte";
import ProgressPanel from "../src/components/ProgressPanel.svelte";
import { mockCreateDocumentJob } from "../src/lib/mock";
import type { JobSummary } from "../src/lib/types";

describe("product surface components", () => {
  it("keeps the saved MiMo key out of the password field and warns about Token Plan eligibility", () => {
    const { body } = render(MimoCredentialSettings, {
      props: {
        nativeDesktop: true,
        initialStatus: {
          configured: true,
          credentialKind: "token_plan",
          baseUrl: "https://token-plan-ams.xiaomimimo.com/v1",
          keyHint: "must-not-be-rendered"
        }
      }
    });
    const passwordInput = body.match(/<input[^>]*type="password"[^>]*>/)?.[0] ?? "";
    expect(body).toContain("Credentials configured");
    expect(body).toContain("https://token-plan-ams.xiaomimimo.com/v1");
    expect(body).toContain("Token Plan endpoints are supported technically.");
    expect(body).toContain("verify that your subscription permits this application use");
    expect(body).not.toContain("must-not-be-rendered");
    expect(passwordInput).toContain('value=""');
  });

  it("uses pay-as-you-go by default without showing the Token Plan warning", () => {
    const { body } = render(MimoCredentialSettings, { props: { nativeDesktop: true } });
    expect(body).toContain("Pay-as-you-go API key");
    expect(body).not.toContain("Token Plan endpoints are supported technically.");
  });

  it("shows bounded core Python library management separately from the runtime", () => {
    const { body } = render(CorePythonLibraries, {
      props: {
        packages: [{
          id: "readio",
          label: "Readio",
          distribution: "readio",
          supportedRequirement: "readio[spacy,documents]>=0.6.9,<0.7",
          installedVersion: "0.6.9",
          state: "ready"
        }],
        nativeDesktop: true,
        loading: false,
        busy: false,
        operation: "",
        message: "",
        onUpdate: vi.fn(),
        onRepair: vi.fn(),
        onUpdateAll: vi.fn()
      }
    });
    expect(body).toContain("Core Python libraries");
    expect(body).toContain("TTSForge stays pinned");
    expect(body).toContain("readio 0.6.9");
    expect(body).toContain("Supported: readio[spacy,documents]>=0.6.9,&lt;0.7");
    expect(body).toContain("Update all");
    expect(body).toContain("Repair");
  });

  it("marks the active destination in a labeled navigation landmark", () => {
    const { body } = render(Navigation, { props: { active: "audiobooks", onNavigate: vi.fn() } });
    expect(body).toContain('<nav aria-label="Main navigation"');
    expect(body).toContain('aria-current="page"');
    expect(body).toContain("Audiobooks");
    expect(body).toContain("Runtime &amp; models");
  });


  it("shows managed and operational audio tools and persistent log metadata when backend is stopped", () => {
    const { body } = render(DiagnosticsPage, {
      props: {
        backend: null,
        native: null,
        system: null,
        managedRuntime: mockDesktopRuntimeStatus(),
        runtime: {
          ready: false,
          problems: [{ code: "ffmpeg_missing", message: "FFmpeg unavailable on backend PATH" }],
          audio: {
            audioexport: { available: true, version: "0.1.8" },
            ffmpeg: { available: false, path: null },
            ffprobe: { available: true, path: "/managed/tools/ffprobe" }
          }
        } as RuntimeResponse,
        logs: {
          directory: "/app-data/logs",
          runtimeLog: "/app-data/logs/runtime.log",
          runtimeLogExists: true,
          runtimeLogBytes: 120,
          backendLog: "/app-data/server/logs/backend.log",
          backendLogExists: false,
          backendLogBytes: null
        },
        busy: false,
        onRefresh: vi.fn(),
        onOpenLogsFolder: vi.fn()
      }
    });

    expect(body).toContain("Managed runtime");
    expect(body).toContain("FFprobe");
    expect(body).toContain("Operational audio runtime");
    expect(body).toContain("/managed/tools/ffprobe");
    expect(body).toContain("Managed FFmpeg is installed, but the backend cannot resolve it on PATH.");
    expect(body).toContain("/app-data/logs/runtime.log");
    expect(body).toContain("Open logs folder");
  });


  it("shows stable voice IDs and keeps unavailable choices disabled", () => {
    const { body } = render(VoiceSelector, {
      props: {
        enabled: true,
        engine: "kokoro",
        target: "v1",
        voice: "af_heart",
        engines: [],
        targets: [],
        voices: [
          {
            id: "af_heart",
            language: "en",
            locale: "en-US",
            language_label: "English",
            gender: "female",
            default: true,
            runtime_available: true
          },
          {
            id: "af_sky",
            language: "en",
            locale: "en-US",
            language_label: "English",
            gender: "unknown",
            default: false,
            runtime_available: false
          }
        ],
        onEngine: vi.fn(),
        onTarget: vi.fn(),
        onVoice: vi.fn(),
        onPreviewVoice: vi.fn()
      }
    });

    expect(body).toContain("af_heart · English · female · default");
    expect(body).toContain('option value="af_heart"');
    expect(body).toMatch(/option value="af_sky"[^>]*disabled/);
  });


  it("shows selectable model tiers and installed state in language-model recovery", () => {
    const inventory = [
      { language: "pt-BR", tier: "sm", model: "pt_core_news_sm", installed: true, spacy_version: "3.8.0", model_version: "3.8.0" },
      { language: "pt-BR", tier: "md", model: "pt_core_news_md", installed: false, spacy_version: "3.8.0", model_version: null },
      { language: "pt-BR", tier: "lg", model: "pt_core_news_lg", installed: false, spacy_version: "3.8.0", model_version: null },
      { language: "pt-BR", tier: "trf", model: "pt_core_news_trf", installed: false, spacy_version: "3.8.0", model_version: null }
    ];
    const renderPanel = (busy: boolean, installError = "") => render(SpacyRecoveryPanel, {
      props: {
        language: "pt-BR",
        recommendedTier: "md",
        recommendedModel: "pt_core_news_md",
        inventory,
        selectedTier: "lg",
        busy,
        retryAvailable: true,
        installError,
        onTierChange: vi.fn(),
        onInstall: vi.fn()
      }
    });

    const available = renderPanel(false);
    expect(available.body).toContain("Model to install");
    expect(available.body).toContain("pt_core_news_sm");
    expect(available.body).toContain("pt_core_news_lg");
    expect(available.body).toContain("Installed");
    expect(available.body).toContain("Missing");
    expect(available.body).toContain("Install selected model and retry");

    const pending = renderPanel(true, "Model download failed.");
    expect(pending.body).toContain("Installing lg model…");
    expect(pending.body).toContain("Model download failed.");
    expect(pending.body).toContain('role="alert"');
    expect(pending.body).toMatch(/button[^>]*disabled/);


    const fallback = render(SpacyRecoveryPanel, {
      props: {
        language: "pt-BR",
        recommendedTier: "md",
        recommendedModel: "pt_core_news_md",
        selectedTier: "md",
        inventory: null,
        inventoryError: "Network unavailable.",
        onTierChange: vi.fn(),
        onInstall: vi.fn()
      }
    });
    expect(fallback.body).toContain("pt_core_news_md");
    expect(fallback.body).toContain("server recommendation remains available");
  });
  it("announces library loading and exposes project refresh controls", () => {
    const { body } = render(LibraryPage, {
      props: {
        root: "/books",
        busy: true,
        onRoot: vi.fn(),
        onBrowseRoot: vi.fn(),
        onRefresh: vi.fn(),
        onSelectProject: vi.fn(),
        onSaveMetadata: vi.fn(),
        onSaveChapters: vi.fn(),
        onRunQc: vi.fn(),
        onOpenOutput: vi.fn()
      }
    });
    expect(body).toContain('aria-busy="true"');
    expect(body).toContain('aria-live="polite">Loading projects');
    expect(body).toContain("No projects were found in this folder.");
  });

  it("renders backend-provided engine options and accessible preview controls", () => {
    const { body } = render(SetupPanel, {
      props: {
        enabled: true,
        previewUrl: "blob:preview",
        engineOptions: [{
          name: "speed",
          value_type: "number",
          required: false,
          default: 1,
          choices: [],
          minimum: 0.5,
          maximum: 2,
          description: "Playback speed multiplier.",
          identity_affecting: false,
          runtime_only: true
        }],
        onLanguage: vi.fn(),
        onChapters: vi.fn(),
        onOutput: vi.fn(),
        onPickOutput: vi.fn(),
        onEngine: vi.fn(),
        onTarget: vi.fn(),
        onVoice: vi.fn(),
        onPreviewVoice: vi.fn(),
        onSpacy: vi.fn(),
        onInstallSpacy: vi.fn(),
        onPause: vi.fn(),
        onSpeechProfile: vi.fn(),
        onEngineOptions: vi.fn()
      }
    });
    expect(body).toContain("Engine options (1)");
    expect(body).toContain("Save audiobook as…");
    expect(body).toContain('aria-label="Voice preview audio"');
  });
  it("links unavailable engine integrations to Runtime & models", () => {
    const { body } = render(SetupPanel, {
      props: {
        engines: [{
          id: "kitten",
          version: null,
          installed: false,
          runnable: false,
          features: ["voices"],
          reason: "Optional engine component is not installed."
        }],
        onManageEngines: vi.fn(),
        onLanguage: vi.fn(),
        onChapters: vi.fn(),
        onOutput: vi.fn(),
        onPickOutput: vi.fn(),
        onEngine: vi.fn(),
        onTarget: vi.fn(),
        onVoice: vi.fn(),
        onPreviewVoice: vi.fn(),
        onSpacy: vi.fn(),
        onInstallSpacy: vi.fn(),
        onPause: vi.fn(),
        onSpeechProfile: vi.fn(),
        onEngineOptions: vi.fn()
      }
    });

    expect(body).toContain("Some engine integrations are missing or unavailable.");
    expect(body).toContain("Manage engines");
  });

  it("explains active-job close behavior and offers tray or cancel choices", () => {
    const { body } = render(ActiveJobCloseDialog, {
      props: {
        open: false,
        busy: false,
        onContinue: vi.fn(),
        onCancelAndQuit: vi.fn(),
        onKeepOpen: vi.fn()
      }
    });
    expect(body).toContain("Keep TTSForge running?");
    expect(body).toContain("Minimize to system tray and continue");
    expect(body).toContain("Cancel job and quit");
    expect(body).toContain("Keep TTSForge open");
  });
  it("renders document inspection and backend workflow controls", () => {
    const { body } = render(DocumentsPage, {
      props: {
        backendReady: false,
        nativeFileActions: false,
        onOpenAudiobooks: vi.fn(),
        onJobSubmitted: vi.fn()
      }
    });
    expect(body).toContain("One-off workflow");
    expect(body).toContain("Source path");
    expect(body).toContain("Voice Profile");
    expect(body).toContain("Output and workspace");
  });

  it("renders one cast binding row per backend-reported logical role", () => {
    const { body } = render(CastBuilder, {
      props: {
        source: "/docs/cast.ssmd.md",
        roles: [
          { name: "narrator", blocks: 1 },
          { name: "host", blocks: 2 },
          { name: "guest", blocks: 1 }
        ],
        defaultRole: "narrator",
        defaultLanguage: "en-US",
        backendReady: true,
        nativeFileActions: false,
        ssmd: true,
        useDocumentRoles: true,
      }
    });
    expect(body).toContain("Cast Builder");
    expect(body).toContain("Voice role bindings");
    expect(body).toContain("host");
    expect(body).toContain("guest");
    expect(body).toContain("Authored SSMD role and prosody directives are not rewritten.");
  });

  it("separates Voice Profiles from Speech Replacements and exposes source-aware scanning", () => {
    const profiles = render(ProfilesPage, { props: { backendReady: false, nativeFileActions: false } });
    expect(profiles.body).toContain("Voice Profiles");
    expect(profiles.body).toContain("Speech Replacements");
    expect(profiles.body).toContain("Create simple narrator Voice Profile");

    const speech = render(SpeechReplacementsPanel, {
      props: { backendReady: false, nativeFileActions: false, initialSource: "/docs/example.ssmd.md" }
    });
    expect(speech.body).toContain("Inspect / Validate");
    expect(speech.body).toContain("Create new profile");
    expect(speech.body).toContain("Source-aware speech-risk inventory");
    expect(speech.body).toContain("/docs/example.ssmd.md");
    expect(speech.body).not.toContain("force profile over source sub");
  });

  it("shows mixed document job identity and omits audiobook chapter details", () => {
    const job = mockCreateDocumentJob();
    const progress = render(ProgressPanel, {
      props: {
        job,
        onCancel: vi.fn(),
        onRetry: vi.fn(),
        onCopyOutput: vi.fn(),
        onOpenOutput: vi.fn()
      }
    });
    expect(progress.body).toContain("Document workflow");
    expect(progress.body).not.toContain("Chapter");

    const summary: JobSummary = {
      id: job.id,
      state: job.state,
      created_at: job.created_at,
      started_at: job.started_at,
      finished_at: job.finished_at,
      project: job.project,
      workspace: job.workspace,
      output: job.output,
      narration_id: job.narration_id,
      retry_of: job.retry_of,
      event_sequence: job.event_sequence,
      kind: job.kind
    };
    const history = render(JobHistory, { props: { jobs: [summary], onSelect: vi.fn() } });
    expect(history.body).toContain("Document");
  });
});
