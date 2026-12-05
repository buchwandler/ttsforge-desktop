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
import JobHistory from "../src/components/JobHistory.svelte";
import ProgressPanel from "../src/components/ProgressPanel.svelte";
import { mockCreateDocumentJob } from "../src/lib/mock";
import type { JobSummary } from "../src/lib/types";

describe("product surface components", () => {
  it("marks the active destination in a labeled navigation landmark", () => {
    const { body } = render(Navigation, { props: { active: "audiobooks", onNavigate: vi.fn() } });
    expect(body).toContain('<nav aria-label="Main navigation"');
    expect(body).toContain('aria-current="page"');
    expect(body).toContain("Audiobooks");
    expect(body).toContain("Runtime &amp; models");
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
