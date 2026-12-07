import type { SpeakFailure } from "./controller";

export type SpacyTier = "sm" | "md" | "lg" | "trf";

export interface SpacyRecoveryDetails {
  language: string;
  tier: SpacyTier;
  model: string | null;
}

export interface SpacyEnsureRequest {
  language: string;
  tier: SpacyTier;
  offline: false;
}

export function spacyRecoveryDetails(failure: SpeakFailure | null): SpacyRecoveryDetails | null {
  if (failure?.code !== "speech_linguistics_required") return null;
  const { language, recommended_spacy_tier: tier, recommended_spacy_model: model } = failure.details;
  if (typeof language !== "string" || !language.trim()) return null;
  if (tier !== "sm" && tier !== "md" && tier !== "lg" && tier !== "trf") return null;
  return { language, tier, model: typeof model === "string" && model.trim() ? model : null };
}


export interface SpacyRecoveryController {
  canRecover(failure: SpeakFailure | null): boolean;
  run(failure: SpeakFailure | null, tier: SpacyTier): Promise<boolean>;
  reset(): void;
}

export function createSpacyRecovery(
  ensure: (request: SpacyEnsureRequest) => Promise<unknown>,
  retry: (tier: SpacyTier) => Promise<void>
): SpacyRecoveryController {
  let busy = false;
  let retried = false;

  return {
    canRecover(failure) {
      return !retried && spacyRecoveryDetails(failure) !== null;
    },
    async run(failure, tier) {
      const details = spacyRecoveryDetails(failure);
      if (!details || busy || retried) return false;
      busy = true;
      try {
        await ensure({ language: details.language, tier, offline: false });
        retried = true;
        await retry(tier);
        return true;
      } finally {
        busy = false;
      }
    },
    reset() {
      retried = false;
    }
  };
}
