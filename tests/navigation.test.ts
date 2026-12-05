import { describe, expect, it } from "vitest";
import { APP_PAGES } from "../src/lib/navigation";

describe("primary navigation", () => {
  it("separates speech, documents, audiobooks, profiles, and supporting pages", () => {
    expect(APP_PAGES.map(({ id }) => id)).toEqual([
      "speak",
      "documents",
      "audiobooks",
      "profiles",
      "jobs",
      "library",
      "runtime",
      "settings",
      "diagnostics"
    ]);
  });

  it("uses user-facing studio labels", () => {
    expect(APP_PAGES.map(({ label }) => label)).toContain("Audiobooks");
    expect(APP_PAGES.map(({ label }) => label)).toContain("Runtime & models");
  });
});
