import type { SpeechSynthesizeRequest } from "../types";
import type { SpeakPreferences } from "../settings";

export function buildSpeakRequest(text: string, preferences: SpeakPreferences): SpeechSynthesizeRequest {
  if (preferences.mode === "profile") {
    return {
      text,
      profile: preferences.profilePath,
      role: preferences.role || null,
      offline: false,
      refresh: false
    };
  }
  return {
    text,
    engine: preferences.engine,
    target: preferences.target,
    voice: preferences.voice || null,
    language: preferences.language,
    engine_options: preferences.engineOptions,
    offline: false,
    refresh: false
  };
}
