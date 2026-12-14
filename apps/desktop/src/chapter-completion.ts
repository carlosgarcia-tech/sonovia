// Wording for the dialog that appears when a chapter was started with one
// voice and the current voice differs.
//
// The strings live here so the unit tests can cover them without a browser and
// the dialog cannot describe the two options in a different order or tone than
// the documentation.

import { engineLabel, voiceSummary } from "./engine";
import { errorCode } from "./model-download";
import type { ChapterProfile, EngineChoice, RenderMode } from "./types";

/** Mode picked in the completion dialog. `null` means the user cancelled. */
export type CompletionChoice = Extract<RenderMode, "finish" | "restart">;

/** True when the render refused to mix engines or voices in one chapter. */
export function isProfileMismatch(error: unknown): boolean {
  return errorCode(error) === "E_RENDER_PROFILE";
}

/** Name of the voice that produced the fragments already in the chapter. */
export function previousVoiceLabel(profile: ChapterProfile | null): string {
  const summary = voiceSummary(profile);
  return summary || "Voz sin registrar";
}

/** Sentence explaining what the dialog is about. */
export function completionIntro(
  title: string,
  profile: ChapterProfile | null,
  current: EngineChoice,
): string {
  return (
    `«${title}» empezó a generarse con ${previousVoiceLabel(profile)}. ` +
    `La voz activa ahora es ${engineLabel(current)}.`
  );
}

/** Consequence of each option, shown inside the dialog. */
export function completionWarning(
  choice: CompletionChoice,
  profile: ChapterProfile | null,
): string {
  if (choice === "restart") {
    return "Se borrará el audio ya generado de este capítulo y se volverá a sintetizar completo con la voz actual. El resto de capítulos no cambia.";
  }
  if (profile?.engine === "edge") {
    return "Solo se sintetizan los fragmentos que faltan con la voz anterior. Necesita conexión: ese texto se enviará al servicio de Microsoft Edge.";
  }
  return "Solo se sintetizan los fragmentos que faltan con la voz anterior. El audio ya generado no se toca.";
}
