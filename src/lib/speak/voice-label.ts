import type { VoiceChoice } from "../types";

export function voiceLabel(item: VoiceChoice): string {
  const language = item.language_label || item.locale || item.language || "";
  return [
    item.id,
    language && language !== item.id ? language : "",
    item.gender !== "unknown" ? item.gender : "",
    item.default ? "default" : ""
  ]
    .filter(Boolean)
    .join(" · ");
}
