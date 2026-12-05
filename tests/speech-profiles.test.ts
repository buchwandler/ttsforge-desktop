import { describe, expect, it } from "vitest";
import { mockInspectSpeechReplacementProfile } from "../src/lib/mock";
import { inventoryStatus, replacementEntries, replacementMap } from "../src/lib/profiles/speech";
import type { SpeechInventory } from "../src/lib/types";

function candidate(overrides: Partial<SpeechInventory["candidates"][number]> = {}): SpeechInventory["candidates"][number] {
  return {
    surface: "ART",
    count: 2,
    reasons: ["all-caps"],
    section_ids: ["chapter-1"],
    existing_spoken_forms: [],
    profile_replacement: null,
    profile_shadowed: false,
    occurrences: [],
    ...overrides
  };
}

describe("speech replacement profiles", () => {
  it("keeps explicit rules separate from backend-derived effective rules", () => {
    const profile = mockInspectSpeechReplacementProfile("/profiles/speech.toml");
    const explicit = replacementEntries(profile, "explicit");
    const effective = replacementEntries(profile, "effective");

    expect(explicit).toContainEqual({ surface: "ART", spoken: "art" });
    expect(explicit).not.toContainEqual({ surface: "ART's", spoken: "art's" });
    expect(effective).toContainEqual({ surface: "ART's", spoken: "art's" });
    expect(effective).toContainEqual({ surface: "ART’s", spoken: "art’s" });
  });

  it("reports source substitution precedence and profile shadowing", () => {
    expect(inventoryStatus(candidate({
      existing_spoken_forms: ["A R T"],
      profile_replacement: "art",
      profile_shadowed: true
    }))).toBe("profile shadowed");
    expect(inventoryStatus(candidate({ existing_spoken_forms: ["A R T"] }))).toBe("existing source substitution");
    expect(inventoryStatus(candidate({ profile_replacement: "art" }))).toBe("covered");
    expect(inventoryStatus(candidate())).toBe("unresolved");
  });

  it("rejects blank and duplicate explicit surfaces before constructing the save payload", () => {
    expect(replacementMap([{ id: 1, surface: "ART", spoken: "art" }])).toEqual({ ART: "art" });
    expect(() => replacementMap([
      { id: 1, surface: "", spoken: "one" }
    ])).toThrow("Each replacement needs a surface form.");
    expect(() => replacementMap([
      { id: 1, surface: "ART", spoken: "art" },
      { id: 2, surface: "ART", spoken: "A R T" }
    ])).toThrow("Duplicate replacement surface: ART");
  });
});
