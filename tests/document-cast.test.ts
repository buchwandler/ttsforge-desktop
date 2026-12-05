import { describe, expect, it } from "vitest";
import { aliasWouldCycle, buildCastBindings, buildCastPreviewRequest, resolveAlias } from "../src/lib/documents/cast";
import { mockCreateDocumentVoiceProfile } from "../src/lib/mock";

describe("document cast bindings", () => {
  it("keeps logical roles distinct while allowing shared physical voices", () => {
    const bindings = buildCastBindings(
      ["narrator", "host", "guest"],
      { host: "", guest: "af_nicole" },
      { host: "narrator" },
      "af_heart",
      { speed: 0.9 }
    );

    expect(bindings).toEqual({
      voices: { narrator: "af_heart", guest: "af_nicole" },
      aliases: { host: "narrator" },
      options: { narrator: { speed: 0.9 }, guest: { speed: 0.9 } }
    });
    expect(resolveAlias(bindings.aliases, "host")).toBe("narrator");
  });

  it("detects direct and transitive alias cycles", () => {
    expect(aliasWouldCycle({}, "host", "host")).toBe(true);
    expect(aliasWouldCycle({ host: "guest" }, "guest", "host")).toBe(true);
    expect(aliasWouldCycle({ guest: "narrator" }, "host", "guest")).toBe(false);
  });

  it("previews the current unsaved alias binding without a persisted profile", () => {
    const request = buildCastPreviewRequest(
      { host: "narrator" },
      "host",
      { narrator: "af_heart" },
      "af_bella",
      "kokoro",
      "v1.0",
      "en-US",
      { speed: 1.1 }
    );

    expect(request).toEqual({
      text: "This is a voice preview.",
      engine: "kokoro",
      target: "v1.0",
      voice: "af_heart",
      language: "en-US",
      engine_options: { speed: 1.1 },
      offline: false,
      refresh: false
    });
    expect(request).not.toHaveProperty("profile");
  });
  it("keeps aliased logical roles visible in the document profile mock", () => {
    const profile = mockCreateDocumentVoiceProfile({
      source: "/docs/cast.ssmd.md",
      output: "/profiles/cast.renderprofile.toml",
      engine: "kokoro",
      target: "v1.0",
      language: "en-US",
      voices: { narrator: "af_heart" },
      aliases: { host: "narrator" },
      default_role: "narrator",
      offline: false,
      refresh: false,
      replace: false
    });

    expect(profile.roles).toMatchObject([
      { role: "narrator", voice: "af_heart" },
      { role: "host", voice: "af_heart", binding_details: { alias: "narrator" } }
    ]);
  });

});
