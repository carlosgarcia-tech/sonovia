// Formatting and error helpers for the offline voice download.
//
// The dialog shows a size before the user commits, the phase while the
// archive is verified and unpacked, and the same wording the shell uses in
// its error codes. Keeping it here lets the unit tests cover the strings
// without a browser.

import type { ModelPhase, ModelProgress } from "./types";

/** Name of the phase shown under the progress bar. */
export function phaseLabel(phase: ModelPhase): string {
  switch (phase) {
    case "downloading":
      return "Descargando";
    case "verifying":
      return "Verificando integridad";
    case "extracting":
      return "Descomprimiendo";
    case "installing":
      return "Instalando";
    case "completed":
      return "Instalada";
  }
}

/** Human name of a voice, falling back to the raw model name. */
export function voiceLabel(voice: string): string {
  if (voice.startsWith("es_")) {
    return "Español";
  }
  if (voice.startsWith("en_")) {
    return "Inglés";
  }
  return voice;
}

/** Whole percentage of the whole run, clamped to 0..100. */
export function downloadPercent(progress: ModelProgress): number {
  const total = progress.overall_total;
  if (!Number.isFinite(total) || total <= 0) {
    return 0;
  }
  const done = Math.min(Math.max(progress.overall_downloaded, 0), total);
  return Math.floor((done / total) * 100);
}

/** Line shown next to the progress bar. */
export function downloadDetail(progress: ModelProgress): string {
  const voice = voiceLabel(progress.voice);
  const phase = phaseLabel(progress.phase);
  const percent = downloadPercent(progress);
  if (progress.phase === "downloading") {
    return `${voice}: ${phase} · ${formatBytes(progress.downloaded)} de ${formatBytes(
      progress.total,
    )} (${percent} %)`;
  }
  return `${voice}: ${phase} · ${percent} %`;
}

/** Size with one decimal below 100 MB, so 67.2 MB does not read as 67 MB. */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return "0 MB";
  }
  const megabytes = bytes / 1_000_000;
  if (megabytes >= 100) {
    return `${Math.round(megabytes)} MB`;
  }
  return `${megabytes.toFixed(1).replace(".", ",")} MB`;
}

/** Stable error code of an IPC rejection, when present. */
export function errorCode(error: unknown): string | null {
  if (error && typeof error === "object") {
    const code = (error as { code?: unknown }).code;
    return typeof code === "string" ? code : null;
  }
  return null;
}

/** Whether the shell rejected the switch because the models are missing. */
export function isMissingModelsError(error: unknown): boolean {
  return errorCode(error) === "E_LOCAL_MODEL";
}

/** Whether the download stopped because the user pressed cancel. */
export function isCancelledDownload(error: unknown): boolean {
  return errorCode(error) === "E_MODEL_CANCELLED";
}
