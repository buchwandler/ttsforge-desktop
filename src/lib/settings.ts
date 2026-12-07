import type { JsonValue } from "./types";
export const LEGACY_SETTINGS_STORAGE_KEY = "ttsforge-studio.settings.v1";
export const V2_SETTINGS_STORAGE_KEY = "ttsforge-studio.settings.v2";

export const PREVIOUS_SETTINGS_STORAGE_KEY = "ttsforge-studio.settings.v3";
export const SETTINGS_STORAGE_KEY = "ttsforge-studio.settings.v4";
const SETTINGS_VERSION = 4;

export interface SpeakPreferences {
  mode: "profile" | "direct";
  profilePath: string;
  role: string;
  engine: string;
  target: string;
  voice: string;
  language: string;
  spacyModelSize: "auto" | "sm" | "md" | "lg" | "trf";
  engineOptions: Record<string, JsonValue>;
  maxCharacters: number;
}

export interface NativePreferences {
  readSelectionShortcut: string;
  stopSpeakingShortcut: string;
  startAtLogin: boolean;
}

export interface StudioSettings {
  libraryRoot: string;
  defaultOutputDirectory: string;
  speechProfilesDirectory: string;
  speak: SpeakPreferences;
  native: NativePreferences;
}

export interface SettingsStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

const defaultSpeak = (): SpeakPreferences => ({
  mode: "profile",
  profilePath: "",
  role: "narrator",
  engine: "",
  target: "",
  voice: "",
  language: "en-US",
  spacyModelSize: "auto",
  engineOptions: {},
  maxCharacters: 10000
});

const defaultNative = (): NativePreferences => ({
  readSelectionShortcut: "Ctrl+Alt+S",
  stopSpeakingShortcut: "Ctrl+Alt+X",
  startAtLogin: false
});

const defaults = (): StudioSettings => ({
  libraryRoot: "",
  defaultOutputDirectory: "",
  speechProfilesDirectory: "",
  speak: defaultSpeak(),
  native: defaultNative()
});

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}
function readStored(storage: SettingsStorage, key: string): unknown {
  try {
    return JSON.parse(storage.getItem(key) || "null");
  } catch {
    return null;
  }
}


function speakFrom(value: unknown): SpeakPreferences {
  const saved = isRecord(value) ? value : {};
  return {
    mode: saved.mode === "direct" ? "direct" : "profile",
    profilePath: typeof saved.profilePath === "string" ? saved.profilePath : "",
    role: typeof saved.role === "string" ? saved.role : "narrator",
    engine: typeof saved.engine === "string" ? saved.engine : "",
    target: typeof saved.target === "string" ? saved.target : "",
    voice: typeof saved.voice === "string" ? saved.voice : "",
    language: typeof saved.language === "string" ? saved.language : "en-US",
    spacyModelSize: saved.spacyModelSize === "sm" || saved.spacyModelSize === "md" || saved.spacyModelSize === "lg" || saved.spacyModelSize === "trf"
      ? saved.spacyModelSize
      : "auto",
    engineOptions: isRecord(saved.engineOptions) ? saved.engineOptions as Record<string, JsonValue> : {},
    maxCharacters: typeof saved.maxCharacters === "number" && Number.isInteger(saved.maxCharacters) && saved.maxCharacters > 0
      ? saved.maxCharacters
      : 10000
  };
}
function nativeFrom(value: unknown): NativePreferences {
  const saved = isRecord(value) ? value : {};
  return {
    readSelectionShortcut: typeof saved.readSelectionShortcut === "string" ? saved.readSelectionShortcut : "Ctrl+Alt+S",
    stopSpeakingShortcut: typeof saved.stopSpeakingShortcut === "string" ? saved.stopSpeakingShortcut : "Ctrl+Alt+X",
    startAtLogin: saved.startAtLogin === true
  };
}


function settingsFrom(value: Record<string, unknown>): StudioSettings {
  return {
    libraryRoot: typeof value.libraryRoot === "string" ? value.libraryRoot : "",
    defaultOutputDirectory: typeof value.defaultOutputDirectory === "string" ? value.defaultOutputDirectory : "",
    speechProfilesDirectory: typeof value.speechProfilesDirectory === "string" ? value.speechProfilesDirectory : "",
    speak: speakFrom(value.speak),
    native: nativeFrom(value.native)
  };
}

export function readSettings(storage: SettingsStorage = window.localStorage): StudioSettings {
  try {
    const current = readStored(storage, SETTINGS_STORAGE_KEY);
    if (isRecord(current) && current.version === SETTINGS_VERSION) return settingsFrom(current);

    const previous = readStored(storage, PREVIOUS_SETTINGS_STORAGE_KEY);
    const version2 = readStored(storage, V2_SETTINGS_STORAGE_KEY);
    const legacy = readStored(storage, LEGACY_SETTINGS_STORAGE_KEY);
    const source = isRecord(previous) && previous.version === 3
      ? previous
      : isRecord(version2) && version2.version === 2
        ? version2
        : legacy;
    if (!isRecord(source)) return defaults();

    const migrated = settingsFrom(source);
    try {
      storage.setItem(SETTINGS_STORAGE_KEY, JSON.stringify({ version: SETTINGS_VERSION, ...migrated }));
    } catch {
      // Keep using the recovered legacy settings when storage cannot be updated.
    }
    return migrated;
  } catch {
    return defaults();
  }
}

export function writeSettings(
  settings: StudioSettings,
  storage: SettingsStorage = window.localStorage
): void {
  try {
    storage.setItem(SETTINGS_STORAGE_KEY, JSON.stringify({ version: SETTINGS_VERSION, ...settings }));
  } catch {
    // Settings are optional; the app remains usable when browser storage is unavailable.
  }
}
