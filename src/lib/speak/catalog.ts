import type { EngineOption, EngineChoice, TargetChoice, VoiceChoice } from "../types";
import type { SpeakPreferences } from "../settings";

export type SpeakCatalogSelection = Pick<SpeakPreferences, "engine" | "target" | "voice" | "engineOptions">;

function selectionFrom(preferences: SpeakPreferences): SpeakCatalogSelection {
  return {
    engine: preferences.engine,
    target: preferences.target,
    voice: preferences.voice,
    engineOptions: preferences.engineOptions
  };
}
export interface SpeakCatalogApi {
  listEngines(signal: AbortSignal): Promise<EngineChoice[]>;
  listTargets(engine: string, language: string, signal: AbortSignal): Promise<TargetChoice[]>;
  listVoices(engine: string, target: string, language: string, signal: AbortSignal): Promise<VoiceChoice[]>;
  listEngineOptions(engine: string, target: string, signal: AbortSignal): Promise<EngineOption[]>;
}

export interface SpeakCatalogResult {
  engines: EngineChoice[];
  targets: TargetChoice[];
  voices: VoiceChoice[];
  engineOptions: EngineOption[];
  selection: SpeakCatalogSelection;
}

export async function loadSpeakCatalog(
  preferences: SpeakPreferences,
  api: SpeakCatalogApi,
  signal: AbortSignal
): Promise<SpeakCatalogResult | null> {
  const engines = await api.listEngines(signal);
  if (signal.aborted) return null;

  const engine = engines.find((item) => item.id === preferences.engine && item.runnable);
  if (!engine) {
    return {
      engines,
      targets: [],
      voices: [],
      engineOptions: [],
      selection: { engine: "", target: "", voice: "", engineOptions: {} }
    };
  }

  if (!preferences.language.trim()) {
    return {
      engines,
      targets: [],
      voices: [],
      engineOptions: [],
      selection: { ...selectionFrom(preferences), target: "", voice: "", engineOptions: {} }
    };
  }

  const targets = await api.listTargets(engine.id, preferences.language.trim(), signal);
  if (signal.aborted) return null;

  const target = targets.find(
    (item) => item.id === preferences.target && item.runtime_available && !item.reference_only
  );
  if (!target) {
    return {
      engines,
      targets,
      voices: [],
      engineOptions: [],
      selection: { ...selectionFrom(preferences), target: "", voice: "", engineOptions: {} }
    };
  }

  const [voices, engineOptions] = await Promise.all([
    api.listVoices(engine.id, target.id, preferences.language.trim(), signal),
    api.listEngineOptions(engine.id, target.id, signal)
  ]);
  if (signal.aborted) return null;

  const voice = voices.find((item) => item.id === preferences.voice && item.runtime_available);
  const optionNames = new Set(engineOptions.map((item) => item.name));
  const savedOptions = Object.fromEntries(
    Object.entries(preferences.engineOptions).filter(([name]) => optionNames.has(name))
  );

  return {
    engines,
    targets,
    voices,
    engineOptions,
    selection: {
      ...selectionFrom(preferences),
      voice: preferences.voice && !voice ? "" : preferences.voice,
      engineOptions: savedOptions
    }
  };
}
