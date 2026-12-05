import type { DocumentInspection, DocumentPreflightRequest } from "../types";

export interface DocumentWorkflowDraft {
  source: string;
  profile: string;
  language: string;
  bundle: string;
  persistentWorkspace: boolean;
  variant: string;
  output: string;
  format: string;
  replaceOutput: boolean;
}

export function buildDocumentPreflightRequest(
  inspection: DocumentInspection,
  draft: DocumentWorkflowDraft
): DocumentPreflightRequest {
  return {
    source: draft.source,
    profile: draft.profile,
    language: draft.language.trim() || null,
    bundle: inspection.capabilities.persistent_workspace && draft.persistentWorkspace
      ? draft.bundle.trim() || null
      : null,
    variant: draft.variant.trim() || null,
    output: draft.output.trim() || null,
    format: draft.format.trim() || inspection.capabilities.default_output_format,
    replace_output: draft.replaceOutput
  };
}


export function isSsmdSource(path: string): boolean {
  const normalized = path.toLowerCase();
  return normalized.endsWith(".ssmd") || normalized.endsWith(".ssmd.md");
}
