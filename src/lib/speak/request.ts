import type { SpeechSynthesizeRequest } from "../types";
import type { SpeakPreferences } from "../settings";

export function buildSpeakRequest(text: string, preferences: SpeakPreferences): SpeechSynthesizeRequest {
  if (preferences.mode === "profile") {
    return {
      text,
      profile: preferences.profilePath,
      role: preferences.role || null,
      spacy_model_size:
        preferences.spacyModelSize === "auto" ? null : preferences.spacyModelSize,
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
    spacy_model_size:
      preferences.spacyModelSize === "auto" ? null : preferences.spacyModelSize,
    engine_options: preferences.engineOptions,
    offline: false,
    refresh: false
  };
}
