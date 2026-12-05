import type { JsonValue, SpeechSynthesizeRequest } from "../types";

export interface CastBindings {
  voices: Record<string, string>;
  aliases: Record<string, string>;
  options: Record<string, Record<string, JsonValue>>;
}

export function aliasWouldCycle(aliases: Record<string, string>, role: string, targetRole: string): boolean {
  const visited = new Set([role]);
  let current = targetRole;
  while (current) {
    if (visited.has(current)) return true;
    visited.add(current);
    current = aliases[current] || "";
  }
  return false;
}

export function resolveAlias(aliases: Record<string, string>, role: string): string {
  const visited = new Set<string>();
  let current = role;
  while (aliases[current] && !visited.has(current)) {
    visited.add(current);
    current = aliases[current];
  }
  return current;
}

export function buildCastBindings(
  roles: string[],
  roleVoices: Record<string, string>,
  aliases: Record<string, string>,
  defaultVoice: string,
  optionValues: Record<string, JsonValue>
): CastBindings {
  const selectedAliases = Object.fromEntries(roles.filter((role) => aliases[role]).map((role) => [role, aliases[role]]));
  const selectedVoices = Object.fromEntries(
    roles
      .filter((role) => !selectedAliases[role])
      .map((role) => [role, roleVoices[role] || defaultVoice])
      .filter((entry) => Boolean(entry[1]))
  );
  const options = Object.fromEntries(
    roles.filter((role) => !selectedAliases[role]).map((role) => [role, optionValues])
  );
  return { voices: selectedVoices, aliases: selectedAliases, options };
}

export function buildCastPreviewRequest(
  aliases: Record<string, string>,
  role: string,
  roleVoices: Record<string, string>,
  defaultVoice: string,
  engine: string,
  target: string,
  language: string,
  options: Record<string, JsonValue>
): SpeechSynthesizeRequest {
  const bindingRole = resolveAlias(aliases, role);
  return {
    text: "This is a voice preview.",
    engine,
    target,
    voice: roleVoices[bindingRole] || defaultVoice || null,
    language,
    engine_options: options,
    offline: false,
    refresh: false
  };
}
