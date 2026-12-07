import { describe, expect, it, vi } from "vitest";
import { TtsForgeApiError } from "../src/lib/api";
import { createSpacyRecovery, spacyRecoveryDetails, type SpacyEnsureRequest, type SpacyTier } from "../src/lib/speak/recovery";
import { createSpeakController, type SpeakState } from "../src/lib/speak/controller";
import { buildSpeakRequest } from "../src/lib/speak/request";
import { loadSpeakCatalog, type SpeakCatalogApi } from "../src/lib/speak/catalog";
import { LatestRequest } from "../src/lib/setup/latest-request";
import type { SpeakPreferences } from "../src/lib/settings";
import { voiceLabel } from "../src/lib/speak/voice-label";
import type { SpeechSynthesizeRequest } from "../src/lib/types";
import type { EngineChoice, EngineOption, TargetChoice, VoiceChoice } from "../src/lib/types";

const preferences: SpeakPreferences = {
  mode: "profile",
  profilePath: "/profiles/narrator.toml",
  role: "reader",
  engine: "kokoro",
  target: "v1",
  voice: "af_heart",
  language: "en-US",
  spacyModelSize: "auto",
  engineOptions: { speed: 0.9 },
  maxCharacters: 100
};



describe("voice labels", () => {
  it("includes stable IDs when language labels are shared and keeps the default marker", () => {
    const baseVoice = {
      language: "en",
      locale: "en-US",
      language_label: "English",
      runtime_available: true
    };
    expect(voiceLabel({ ...baseVoice, id: "af_heart", gender: "female", default: true }))
      .toBe("af_heart · English · female · default");
    expect(voiceLabel({ ...baseVoice, id: "af_sky", gender: "unknown", default: false }))
      .toBe("af_sky · English");
  });
});


const catalogEngine: EngineChoice = {
  id: "kokoro",
  version: "1.0",
  installed: true,
  runnable: true,
  features: [],
  reason: null
};

const catalogTarget: TargetChoice = {
  id: "v1",
  languages: ["en"],
  status: "ready",
  runtime_available: true,
  default_voice: "af_heart",
  voice_count: 2,
  qualities: [],
  voice_mode: "preset",
  sample_rate: 24000,
  features: [],
  reference_only: false
};

const catalogVoice: VoiceChoice = {
  id: "af_heart",
  language: "en",
  locale: "en-US",
  language_label: "English",
  gender: "female",
  default: true,
  runtime_available: true
};

const catalogOption: EngineOption = {
  name: "speed",
  value_type: "number",
  required: false,
  default: 1,
  choices: [],
  minimum: 0.5,
  maximum: 2,
  description: "Speech speed",
  identity_affecting: false,
  runtime_only: false
};

function createCatalogApi(overrides: Partial<SpeakCatalogApi> = {}): SpeakCatalogApi {
  return {
    listEngines: overrides.listEngines ?? vi.fn(async () => [catalogEngine]),
    listTargets: overrides.listTargets ?? vi.fn(async () => [catalogTarget]),
    listVoices: overrides.listVoices ?? vi.fn(async () => [catalogVoice]),
    listEngineOptions: overrides.listEngineOptions ?? vi.fn(async () => [catalogOption])
  };
}

const catalogPreferences: SpeakPreferences = {
  ...preferences,
  mode: "direct",
  engine: "kokoro",
  target: "v1",
  voice: "af_heart",
  engineOptions: { speed: 0.9, removed_option: true }
};

describe("Speak catalog hydration", () => {
  it("preserves valid engine, target, voice, and option values", async () => {
    const api = createCatalogApi();
    const result = await loadSpeakCatalog(catalogPreferences, api, new AbortController().signal);

    expect(result?.selection).toEqual({
      engine: "kokoro",
      target: "v1",
      voice: "af_heart",
      engineOptions: { speed: 0.9 }
    });
    expect(api.listVoices).toHaveBeenCalled();
    expect(api.listEngineOptions).toHaveBeenCalled();
  });

  it("clears dependent choices when the saved engine is unavailable", async () => {
    const api = createCatalogApi({ listEngines: vi.fn(async () => [{ ...catalogEngine, runnable: false }]) });
    const result = await loadSpeakCatalog(catalogPreferences, api, new AbortController().signal);

    expect(result?.selection).toEqual({ engine: "", target: "", voice: "", engineOptions: {} });
    expect(api.listTargets).not.toHaveBeenCalled();
  });

  it("clears target, voice, and options when the saved target is no longer runnable", async () => {
    const api = createCatalogApi({ listTargets: vi.fn(async () => [{ ...catalogTarget, runtime_available: false }]) });
    const result = await loadSpeakCatalog(catalogPreferences, api, new AbortController().signal);

    expect(result?.selection).toEqual({ engine: "kokoro", target: "", voice: "", engineOptions: {} });
    expect(api.listVoices).not.toHaveBeenCalled();
    expect(api.listEngineOptions).not.toHaveBeenCalled();
  });

  it("clears unavailable saved voices and removes option keys absent from the refreshed catalog", async () => {
    const api = createCatalogApi({ listVoices: vi.fn(async () => [{ ...catalogVoice, runtime_available: false }]) });
    const result = await loadSpeakCatalog(catalogPreferences, api, new AbortController().signal);

    expect(result?.selection.voice).toBe("");
    expect(result?.selection.engineOptions).toEqual({ speed: 0.9 });
  });

  it("ignores a catalog response after a newer request begins", async () => {
    let complete!: (engines: EngineChoice[]) => void;
    const latest = new LatestRequest();
    const first = latest.begin();
    const pendingApi = createCatalogApi({
      listEngines: vi.fn(() => new Promise<EngineChoice[]>((resolve) => { complete = resolve; }))
    });
    const pending = loadSpeakCatalog(catalogPreferences, pendingApi, first.signal);
    const current = latest.begin();
    complete([catalogEngine]);

    await expect(pending).resolves.toBeNull();
    expect(first.signal.aborted).toBe(true);
    await expect(loadSpeakCatalog(catalogPreferences, createCatalogApi(), current.signal)).resolves.toMatchObject({
      selection: { engine: "kokoro", target: "v1", voice: "af_heart" }
    });
  });
});


describe("spaCy recovery", () => {
  const failure = {
    message: "A local language model is required.",
    code: "speech_linguistics_required",
    details: {
      language: "pt-BR",
      recommended_spacy_tier: "md",
      recommended_spacy_model: "pt_core_news_md"
    }
  };

  it("provisions the explicitly selected tier instead of the server recommendation, then retries once", async () => {
    const ensure = vi.fn(async (_request: SpacyEnsureRequest) => ({}));
    const requests: SpeechSynthesizeRequest[] = [];
    const retry = vi.fn(async (tier: SpacyTier) => {
      requests.push({ ...buildSpeakRequest("hello", preferences), spacy_model_size: tier });
    });
    const recovery = createSpacyRecovery(ensure, retry);

    expect(recovery.canRecover(failure)).toBe(true);
    await expect(recovery.run(failure, "lg")).resolves.toBe(true);
    expect(ensure).toHaveBeenCalledWith({ language: "pt-BR", tier: "lg", offline: false });
    expect(retry).toHaveBeenCalledWith("lg");
    expect(requests[0].spacy_model_size).toBe("lg");
    expect(recovery.canRecover(failure)).toBe(false);
    await expect(recovery.run(failure, "lg")).resolves.toBe(false);
    expect(retry).toHaveBeenCalledTimes(1);
  });

  it("does not retry after installation failure and rejects invalid or unrelated error details", async () => {
    const ensure = vi.fn(async () => { throw new Error("Download failed."); });
    const retry = vi.fn(async () => {});
    const recovery = createSpacyRecovery(ensure, retry);

    await expect(recovery.run(failure, "md")).rejects.toThrow("Download failed.");
    expect(recovery.canRecover(failure)).toBe(true);
    expect(retry).not.toHaveBeenCalled();
    expect(spacyRecoveryDetails({ ...failure, code: "other_error" })).toBeNull();
    expect(spacyRecoveryDetails({ ...failure, details: { language: "en", recommended_spacy_tier: "invalid" } })).toBeNull();
    expect(spacyRecoveryDetails({ ...failure, details: { recommended_spacy_tier: "sm" } })).toBeNull();
    expect(recovery.canRecover({ ...failure, code: "other_error" })).toBe(false);
  });
});
function stateOf(controller: ReturnType<typeof createSpeakController>): () => SpeakState {
  let state: SpeakState = { phase: "idle", error: null };
  controller.state.subscribe((value) => { state = value; });
  return () => state;
}

describe("Speak request selection", () => {
  it("sends only saved-profile settings in profile mode", () => {
    expect(buildSpeakRequest("hello", preferences)).toEqual({
      text: "hello",
      profile: "/profiles/narrator.toml",
      role: "reader",
      spacy_model_size: null,
      offline: false,
      refresh: false
    });
  });


  it("sends an explicitly selected spaCy tier for profile and direct requests", () => {
    const selected = { ...preferences, spacyModelSize: "lg" as const };

    expect(buildSpeakRequest("hello", selected).spacy_model_size).toBe("lg");
    expect(buildSpeakRequest("hello", { ...selected, mode: "direct" }).spacy_model_size).toBe("lg");
  });

  it("sends only direct-voice settings in direct mode", () => {
    const request = buildSpeakRequest("hello", { ...preferences, mode: "direct" });
    expect(request).toEqual({
      text: "hello",
      engine: "kokoro",
      target: "v1",
      voice: "af_heart",
      language: "en-US",
      spacy_model_size: null,
      engine_options: { speed: 0.9 },
      offline: false,
      refresh: false
    });
    expect(request).not.toHaveProperty("profile");
    expect(request).not.toHaveProperty("role");
  });
});

describe("Speak controller", () => {
  it("aborts an older request and ignores its stale response", async () => {
    const pending: Array<{ resolve: (audio: Blob) => void; signal: AbortSignal }> = [];
    const synthesize = vi.fn((_request: SpeechSynthesizeRequest, signal: AbortSignal) => new Promise<Blob>((resolve) => {
      pending.push({ resolve, signal });
    }));
    const player = { play: vi.fn(async (_audio: Blob) => {}), stop: vi.fn() };
    const controller = createSpeakController(synthesize, player);
    const getState = stateOf(controller);
    const request = buildSpeakRequest("speech", preferences);

    const oldRequest = controller.speak("old speech", request, 100);
    const oldPending = pending[0];
    const newRequest = controller.speak("new speech", request, 100);
    const newPending = pending[1];
    expect(oldPending.signal.aborted).toBe(true);
    expect(getState().phase).toBe("synthesizing");

    const newestAudio = new Blob(["new"]);
    newPending.resolve(newestAudio);
    await newRequest;
    oldPending.resolve(new Blob(["old"]));
    await oldRequest;

    expect(player.play).toHaveBeenCalledTimes(1);
    expect(player.play).toHaveBeenCalledWith(newestAudio);
    expect(getState()).toEqual({ phase: "idle", error: null });
    controller.dispose();
  });

  it("stop aborts synthesis and prevents a late response from starting playback", async () => {
    let resolve!: (audio: Blob) => void;
    let signal!: AbortSignal;
    const synthesize = vi.fn((_request: SpeechSynthesizeRequest, requestSignal: AbortSignal) => {
      signal = requestSignal;
      return new Promise<Blob>((complete) => { resolve = complete; });
    });
    const player = { play: vi.fn(async (_audio: Blob) => {}), stop: vi.fn() };
    const controller = createSpeakController(synthesize, player);
    const getState = stateOf(controller);
    const task = controller.speak("private text", buildSpeakRequest("private text", preferences), 100);

    controller.stop();
    expect(signal.aborted).toBe(true);
    resolve(new Blob(["late"]));
    await task;

    expect(player.play).not.toHaveBeenCalled();
    expect(getState()).toEqual({ phase: "idle", error: null });
  });

  it("enforces the character limit without submitting or persisting input", async () => {
    const synthesize = vi.fn(async () => new Blob(["audio"]));
    const player = { play: vi.fn(async (_audio: Blob) => {}), stop: vi.fn() };
    const controller = createSpeakController(synthesize, player);
    const getState = stateOf(controller);
    const privateText = "one two three";

    await controller.speak(privateText, buildSpeakRequest(privateText, preferences), 5);

    expect(synthesize).not.toHaveBeenCalled();
    expect(player.play).not.toHaveBeenCalled();
    expect(getState()).toEqual({ phase: "error", error: { message: "Text exceeds the 5-character limit.", code: null, details: {} } });
    expect(JSON.stringify(preferences)).not.toContain(privateText);
  });


  it("preserves structured Readio errors with their code and details", async () => {
    const apiFailure = new TtsForgeApiError(422, {
      type: "validation_error",
      message: "A local language model is required.",
      category: "validation",
      code: "speech_linguistics_required",
      stage: null,
      package: null,
      selector: null,
      details: { language: "en-US", recommended_spacy_tier: "sm", recommended_spacy_model: "en_core_web_sm" }
    });
    const synthesize = vi.fn(async (_request: SpeechSynthesizeRequest, _signal: AbortSignal): Promise<Blob> => {
      throw apiFailure;
    });
    const controller = createSpeakController(synthesize, { play: vi.fn(async () => {}), stop: vi.fn() });
    const getState = stateOf(controller);

    await controller.speak("speech", buildSpeakRequest("speech", preferences), 100);

    expect(getState().error).toEqual({
      message: apiFailure.message,
      code: "speech_linguistics_required",
      details: { language: "en-US", recommended_spacy_tier: "sm", recommended_spacy_model: "en_core_web_sm" }
    });
    controller.dispose();
  });


  it("does not offer spaCy recovery for an ordinary synthesis error", async () => {
    const synthesize = vi.fn(async (_request: SpeechSynthesizeRequest, _signal: AbortSignal): Promise<Blob> => {
      throw new Error("Backend unavailable.");
    });
    const controller = createSpeakController(synthesize, { play: vi.fn(async () => {}), stop: vi.fn() });
    const getState = stateOf(controller);

    await controller.speak("speech", buildSpeakRequest("speech", preferences), 100);

    expect(getState().error).toEqual({ message: "Backend unavailable.", code: null, details: {} });
    expect(spacyRecoveryDetails(getState().error)).toBeNull();
    controller.dispose();
  });

  it("counts Unicode code points when enforcing the character limit", async () => {
    const synthesize = vi.fn(async () => new Blob(["audio"]));
    const player = { play: vi.fn(async (_audio: Blob) => {}), stop: vi.fn() };
    const controller = createSpeakController(synthesize, player);

    await controller.speak("🌿", buildSpeakRequest("🌿", preferences), 1);

    expect(synthesize).toHaveBeenCalledTimes(1);
  });
});
