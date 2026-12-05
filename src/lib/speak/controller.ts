import { writable, type Readable } from "svelte/store";
import type { SpeechSynthesizeRequest } from "../types";

export type SpeakPhase = "idle" | "synthesizing" | "playing" | "error";

export interface SpeakState {
  phase: SpeakPhase;
  error: string | null;
}

export interface SpeakPlayer {
  play(audio: Blob): Promise<void>;
  stop(): void;
}

export type SpeechSynthesis = (request: SpeechSynthesizeRequest, signal: AbortSignal) => Promise<Blob>;

export interface SpeakController {
  state: Readable<SpeakState>;
  speak(text: string, request: SpeechSynthesizeRequest, maxCharacters: number): Promise<void>;
  stop(): void;
  dispose(): void;
}

export function createSpeakController(synthesize: SpeechSynthesis, player: SpeakPlayer): SpeakController {
  const store = writable<SpeakState>({ phase: "idle", error: null });
  let generation = 0;
  let activeRequest: AbortController | null = null;

  function stop(): void {
    generation += 1;
    activeRequest?.abort();
    activeRequest = null;
    player.stop();
    store.set({ phase: "idle", error: null });
  }

  async function speak(text: string, request: SpeechSynthesizeRequest, maxCharacters: number): Promise<void> {
    generation += 1;
    const requestGeneration = generation;
    activeRequest?.abort();
    player.stop();
    activeRequest = null;

    if (!text.trim()) {
      store.set({ phase: "error", error: "Enter text to speak." });
      return;
    }
    if ([...text].length > maxCharacters) {
      store.set({ phase: "error", error: `Text exceeds the ${maxCharacters}-character limit.` });
      return;
    }

    const controller = new AbortController();
    activeRequest = controller;
    store.set({ phase: "synthesizing", error: null });
    try {
      const audio = await synthesize({ ...request, text }, controller.signal);
      if (requestGeneration !== generation || controller.signal.aborted) return;
      store.set({ phase: "playing", error: null });
      await player.play(audio);
      if (requestGeneration === generation) store.set({ phase: "idle", error: null });
    } catch (reason) {
      if (requestGeneration !== generation || controller.signal.aborted) return;
      store.set({ phase: "error", error: reason instanceof Error ? reason.message : String(reason) });
    } finally {
      if (requestGeneration === generation) activeRequest = null;
    }
  }

  return {
    state: { subscribe: store.subscribe },
    speak,
    stop,
    dispose: stop
  };
}
