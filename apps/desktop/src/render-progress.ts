// Pure math for the render progress bar. The UI feeds it real fragment counts
// read from the store; it never invents a percentage.

export interface RenderProgress {
  /** Total fragments persisted for the chapter. */
  total: number;
  /** Fragments already validated. */
  validated: number;
  /** Fragments still pending or failed. */
  pending: number;
  /** Whole percentage in the range 0..100. */
  percent: number;
  /** Fragments validated since the first observation. */
  newValidated: number;
  /** Approximate remaining time, or null while there is not enough data. */
  remainingMs: number | null;
}

export interface RenderProgressInput {
  total: number;
  validated: number;
  /** Validated count seen when the chapter became observable. */
  baselineValidated: number;
  /** Time elapsed since that first observation. */
  elapsedMs: number;
}

/** Minimum number of new fragments before estimating a remaining time. */
export const MIN_FRAGMENTS_FOR_ESTIMATE = 3;

/** Builds a safe progress snapshot from raw counters. */
export function calculateRenderProgress(input: RenderProgressInput): RenderProgress {
  const total = safeCount(input.total);
  const validated = Math.min(total, safeCount(input.validated));
  const baseline = Math.min(validated, safeCount(input.baselineValidated));
  const pending = total - validated;
  const percent = total === 0 ? 0 : Math.floor((validated / total) * 100);
  const newValidated = validated - baseline;

  let remainingMs: number | null = null;
  if (total === 0) {
    remainingMs = null;
  } else if (pending === 0) {
    remainingMs = 0;
  } else if (
    newValidated >= MIN_FRAGMENTS_FOR_ESTIMATE &&
    Number.isFinite(input.elapsedMs) &&
    input.elapsedMs > 0
  ) {
    remainingMs = Math.round((input.elapsedMs / newValidated) * pending);
  }

  return {
    total,
    validated,
    pending,
    percent,
    newValidated,
    remainingMs,
  };
}

/** Text for the progress line below the status message. */
export function renderProgressDetail(progress: RenderProgress): string {
  if (progress.total === 0) {
    return "";
  }
  const parts = [
    `${progress.validated} de ${progress.total} fragmentos`,
    `${progress.percent} %`,
  ];
  if (progress.pending === 0) {
    parts.push("completo");
  } else if (progress.remainingMs === null) {
    parts.push("Calculando…");
  } else {
    parts.push(`faltan aprox. ${formatApproxDuration(progress.remainingMs)}`);
  }
  return parts.join(" · ");
}

/** Formats a duration as a short approximate string. */
export function formatApproxDuration(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) {
    return "0 s";
  }
  const seconds = Math.ceil(ms / 1_000);
  if (seconds < 60) {
    return `${seconds} s`;
  }
  const minutes = Math.ceil(seconds / 60);
  if (minutes < 60) {
    return `${minutes} min`;
  }
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return rest === 0 ? `${hours} h` : `${hours} h ${rest} min`;
}

function safeCount(value: number): number {
  if (!Number.isFinite(value) || value <= 0) {
    return 0;
  }
  return Math.floor(value);
}
