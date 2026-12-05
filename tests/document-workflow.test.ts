import { describe, expect, it } from "vitest";
import { mockDocumentInspection } from "../src/lib/mock";
import { buildDocumentPreflightRequest, isSsmdSource } from "../src/lib/documents/workflow";

describe("document preflight requests", () => {
  it("uses backend capability defaults and only requests supported persistent workspaces", () => {
    const inspection = mockDocumentInspection("/source.pdf");
    const request = buildDocumentPreflightRequest(inspection, {
      source: "/source.pdf",
      profile: "/voice.json",
      language: "en-US",
      bundle: "/workspace",
      persistentWorkspace: true,
      variant: "default",
      output: "/output.mp3",
      format: "",
      replaceOutput: false
    });

    expect(request).toEqual({
      source: "/source.pdf",
      profile: "/voice.json",
      language: "en-US",
      bundle: "/workspace",
      variant: "default",
      output: "/output.mp3",
      format: inspection.capabilities.default_output_format,
      replace_output: false
    });

    const unsupportedWorkspace = buildDocumentPreflightRequest({
      ...inspection,
      capabilities: { ...inspection.capabilities, persistent_workspace: false }
    }, {
      source: "/source.pdf",
      profile: "/voice.json",
      language: "",
      bundle: "/ignored-workspace",
      persistentWorkspace: true,
      variant: "",
      output: "",
      format: "wav",
      replaceOutput: true
    });
    expect(unsupportedWorkspace).toMatchObject({
      language: null,
      bundle: null,
      variant: null,
      output: null,
      format: "wav",
      replace_output: true
    });
  });
  it("only requests logical-role inspection for SSMD sources", () => {
    expect(isSsmdSource("/docs/cast.ssmd.md")).toBe(true);
    expect(isSsmdSource("/docs/cast.SSMD")).toBe(true);
    expect(isSsmdSource("/docs/notes.md")).toBe(false);
    expect(isSsmdSource("/docs/book.epub")).toBe(false);
  });

});
