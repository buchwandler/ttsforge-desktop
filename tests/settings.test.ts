import { describe, expect, it } from "vitest";
import {
  LEGACY_SETTINGS_STORAGE_KEY,
  PREVIOUS_SETTINGS_STORAGE_KEY,
  V2_SETTINGS_STORAGE_KEY,
  readSettings,
  SETTINGS_STORAGE_KEY,
  writeSettings,
  type SettingsStorage,
  type StudioSettings
} from "../src/lib/settings";

function storage(initial: Record<string, string> = {}): SettingsStorage {
  const values = new Map(Object.entries(initial));
  return {
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => { values.set(key, value); }
  };
}

const defaultSettings: StudioSettings = {
  libraryRoot: "",
  defaultOutputDirectory: "",
  speechProfilesDirectory: "",
  speak: {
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
  },
  native: {
    readSelectionShortcut: "Ctrl+Alt+S",
    stopSpeakingShortcut: "Ctrl+Alt+X",
    startAtLogin: false
  }
};

describe("studio settings", () => {
  it("uses empty preferences when no saved value exists", () => {
    expect(readSettings(storage())).toEqual(defaultSettings);
  });

  it("migrates version one preferences without deleting their saved data", () => {
    const saved = storage({
      [LEGACY_SETTINGS_STORAGE_KEY]: JSON.stringify({
        libraryRoot: "/books",
        defaultOutputDirectory: "/exports",
        speechProfilesDirectory: "/profiles",
        ignored: true
      })
    });
    const settings = { ...defaultSettings, libraryRoot: "/books", defaultOutputDirectory: "/exports", speechProfilesDirectory: "/profiles" };

    expect(readSettings(saved)).toEqual(settings);
    expect(JSON.parse(saved.getItem(SETTINGS_STORAGE_KEY) || "null")).toEqual({ version: 4, ...settings });
    expect(JSON.parse(saved.getItem(LEGACY_SETTINGS_STORAGE_KEY) || "null")).toMatchObject({ libraryRoot: "/books" });
  });

  it("migrates version two settings while retaining prior settings data", () => {
    const prior = {
      libraryRoot: "/books",
      defaultOutputDirectory: "/exports",
      speechProfilesDirectory: "/profiles"
    };
    const saved = storage({ [V2_SETTINGS_STORAGE_KEY]: JSON.stringify({ version: 2, ...prior }) });
    const settings = { ...defaultSettings, ...prior };

    expect(readSettings(saved)).toEqual(settings);
    expect(JSON.parse(saved.getItem(SETTINGS_STORAGE_KEY) || "null")).toEqual({ version: 4, ...settings });
    expect(JSON.parse(saved.getItem(V2_SETTINGS_STORAGE_KEY) || "null")).toMatchObject({ version: 2, ...prior });
  });


  it("migrates version three preferences with Auto as the default tier", () => {
    const prior = { version: 3, libraryRoot: "/books", speak: { mode: "direct" } };
    const saved = storage({ [PREVIOUS_SETTINGS_STORAGE_KEY]: JSON.stringify(prior) });

    expect(readSettings(saved).speak).toMatchObject({ mode: "direct", spacyModelSize: "auto" });
    expect(JSON.parse(saved.getItem(SETTINGS_STORAGE_KEY) || "null")).toMatchObject({ version: 4 });
    expect(JSON.parse(saved.getItem(PREVIOUS_SETTINGS_STORAGE_KEY) || "null")).toEqual(prior);
  });

  it("reads the versioned schema and normalizes malformed Speak preferences", () => {
    const saved = storage({
      [SETTINGS_STORAGE_KEY]: JSON.stringify({
        version: 4,
        libraryRoot: "/books",
        defaultOutputDirectory: "/exports",
        speechProfilesDirectory: 12,
        speak: { mode: "direct", profilePath: 2, maxCharacters: -1, ignored: true }
      })
    });
    expect(readSettings(saved)).toEqual({
      ...defaultSettings,
      libraryRoot: "/books",
      defaultOutputDirectory: "/exports",
      speak: { ...defaultSettings.speak, mode: "direct" }
    });
  });

  it("persists only Speak preferences and the current schema version", () => {
    const saved = storage();
    const settings: StudioSettings = {
      ...defaultSettings,
      libraryRoot: "/books",
      defaultOutputDirectory: "/exports",
      speechProfilesDirectory: "/profiles",
      speak: {
        mode: "direct",
        profilePath: "",
        role: "narrator",
        engine: "kokoro",
        target: "v1.0",
        voice: "af_heart",
        language: "en-US",
        spacyModelSize: "lg",
        engineOptions: { speed: 0.9 },
        maxCharacters: 4200
      }
    };
    writeSettings(settings, saved);
    const persisted = JSON.parse(saved.getItem(SETTINGS_STORAGE_KEY) || "null");
    expect(persisted).toEqual({ version: 4, ...settings });
    expect(JSON.stringify(persisted)).not.toContain("Speak text");
    expect(readSettings(saved)).toEqual(settings);
  });
  it("recovers older saved settings when the current entry is malformed", () => {
    const saved = storage({
      [SETTINGS_STORAGE_KEY]: "not-json",
      [PREVIOUS_SETTINGS_STORAGE_KEY]: JSON.stringify({
        version: 3,
        libraryRoot: "/recovered",
        defaultOutputDirectory: "",
        speechProfilesDirectory: ""
      })
    });
    expect(readSettings(saved).libraryRoot).toBe("/recovered");
  });
});
