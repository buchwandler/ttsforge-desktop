import type { SpeechInventory, SpeechReplacementProfile } from "../types";

export type SpeechInventoryStatus = "profile shadowed" | "existing source substitution" | "covered" | "unresolved";
export type ReplacementRule = { id: number; surface: string; spoken: string };

export function inventoryStatus(candidate: SpeechInventory["candidates"][number]): SpeechInventoryStatus {
  if (candidate.profile_shadowed) return "profile shadowed";
  if (candidate.existing_spoken_forms.length) return "existing source substitution";
  if (candidate.profile_replacement !== null) return "covered";
  return "unresolved";
}

export function replacementEntries(
  profile: SpeechReplacementProfile,
  view: "explicit" | "effective"
): Array<{ surface: string; spoken: string }> {
  const replacements = view === "explicit" ? profile.replacements : profile.effective_replacements;
  return Object.entries(replacements).map(([surface, spoken]) => ({ surface, spoken }));
}

export function replacementMap(rules: ReplacementRule[]): Record<string, string> {
  const replacements: Record<string, string> = {};
  for (const rule of rules) {
    if (!rule.surface) throw new Error("Each replacement needs a surface form.");
    if (Object.hasOwn(replacements, rule.surface)) throw new Error(`Duplicate replacement surface: ${rule.surface}`);
    replacements[rule.surface] = rule.spoken;
  }
  return replacements;
}
