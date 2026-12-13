// Presentation rules for the voice selector and the per-chapter engine badge.
//
// The labels live here so the selector, the status line and the chapter list
// cannot describe the same engine in different words.

import type { ChapterProfile, EngineChoice } from "./types";

export interface EngineOption {
  value: EngineChoice;
  label: string;
}

export const ENGINE_OPTIONS: readonly EngineOption[] = [
  { value: "edge", label: "En línea (Edge)" },
  { value: "local", label: "Sin conexión (CPU)" },
];

/** Human-readable name of an engine. */
export function engineLabel(engine: EngineChoice): string {
  return ENGINE_OPTIONS.find((option) => option.value === engine)?.label ?? engine;
}

/**
 * Describes which engine and voices produced a chapter, for the chapter row.
 *
 * Returns an empty string when the chapter has no recorded profile, which is
 * the case before its first fragment is synthesized.
 */
export function voiceSummary(profile: ChapterProfile | null): string {
  if (!profile) {
    return "";
  }
  const label = engineLabel(profile.engine);
  const voices = [...new Set([profile.voice_es, profile.voice_en])].filter(
    (voice): voice is string => Boolean(voice),
  );
  return voices.length === 0 ? label : `${label} · ${voices.join(" / ")}`;
}
