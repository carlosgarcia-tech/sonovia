// Pure player helpers. Keeping them free of DOM access makes the resume rules
// easy to test without a browser.

/** Minimum interval between automatic resume saves. */
export const SAVE_INTERVAL_MS = 5_000;

/**
 * Converts a saved mark into a safe seek target.
 *
 * A mark at or past the end would immediately finish the track, so it is
 * clamped one second before the duration. Unknown durations keep the mark.
 */
export function resumeTarget(positionMs: number, durationMs: number): number {
  if (!Number.isFinite(positionMs) || positionMs <= 0) {
    return 0;
  }
  if (!Number.isFinite(durationMs) || durationMs <= 0) {
    return Math.floor(positionMs);
  }
  const limit = Math.max(0, durationMs - 1_000);
  return Math.min(Math.floor(positionMs), limit);
}

/** Formats milliseconds as `m:ss` or `h:mm:ss`. */
export function formatTime(positionMs: number): string {
  if (!Number.isFinite(positionMs) || positionMs < 0) {
    return "0:00";
  }
  const totalSeconds = Math.floor(positionMs / 1_000);
  const seconds = totalSeconds % 60;
  const minutes = Math.floor(totalSeconds / 60) % 60;
  const hours = Math.floor(totalSeconds / 3_600);
  const padded = seconds.toString().padStart(2, "0");
  if (hours > 0) {
    return `${hours}:${minutes.toString().padStart(2, "0")}:${padded}`;
  }
  return `${minutes}:${padded}`;
}

/** Whether enough time has passed since the last automatic save. */
export function shouldSave(lastSavedMs: number, currentMs: number): boolean {
  return currentMs >= 0 && currentMs - lastSavedMs >= SAVE_INTERVAL_MS;
}

/** Reading percentage in the range 0..100. */
export function progressPercent(positionMs: number, durationMs: number): number {
  if (!Number.isFinite(positionMs) || !Number.isFinite(durationMs) || durationMs <= 0) {
    return 0;
  }
  return Math.min(100, Math.max(0, (positionMs / durationMs) * 100));
}

/** Short label for a saved mark. */
export function resumeLabel(positionMs: number): string {
  return `Reanudar en ${formatTime(positionMs)}`;
}

/** Current time, total and remaining time for the player line. */
export function timeSummary(positionMs: number, durationMs: number): string {
  const safePosition = Number.isFinite(positionMs) && positionMs > 0 ? positionMs : 0;
  const safeDuration = Number.isFinite(durationMs) && durationMs > 0 ? durationMs : 0;
  const remaining = Math.max(0, safeDuration - safePosition);
  return `${formatTime(safePosition)} / ${formatTime(safeDuration)} · quedan ${formatTime(remaining)}`;
}
