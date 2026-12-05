import { describe, expect, it, vi } from "vitest";
import { createSpeakController, type SpeakState } from "../src/lib/speak/controller";
import { buildSpeakRequest } from "../src/lib/speak/request";
import type { SpeakPreferences } from "../src/lib/settings";
import type { SpeechSynthesizeRequest } from "../src/lib/types";

const preferences: SpeakPreferences = {
  mode: "profile",
  profilePath: "/profiles/narrator.toml",
  role: "reader",
  engine: "kokoro",
  target: "v1",
  voice: "af_heart",
  language: "en-US",
  engineOptions: { speed: 0.9 },
  maxCharacters: 100
};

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
      offline: false,
      refresh: false
    });
  });

  it("sends only direct-voice settings in direct mode", () => {
    const request = buildSpeakRequest("hello", { ...preferences, mode: "direct" });
    expect(request).toEqual({
      text: "hello",
      engine: "kokoro",
      target: "v1",
      voice: "af_heart",
      language: "en-US",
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
    expect(getState()).toEqual({ phase: "error", error: "Text exceeds the 5-character limit." });
    expect(JSON.stringify(preferences)).not.toContain(privateText);
  });

  it("counts Unicode code points when enforcing the character limit", async () => {
    const synthesize = vi.fn(async () => new Blob(["audio"]));
    const player = { play: vi.fn(async (_audio: Blob) => {}), stop: vi.fn() };
    const controller = createSpeakController(synthesize, player);

    await controller.speak("🌿", buildSpeakRequest("🌿", preferences), 1);

    expect(synthesize).toHaveBeenCalledTimes(1);
  });
});
