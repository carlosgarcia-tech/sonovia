// Presentation rules for one chapter row.
//
// The row, its button labels and its disabled state all come from this module,
// so the book panel and the outline cannot drift apart.

import type { Operation } from "./operation";
import { isBusy, isRenderingChapter } from "./operation";
import { formatTime } from "./player";
import type { RenderProgress } from "./render-progress";
import type { ChapterView } from "./types";

export type PlaybackState =
  | "idle"
  | "loading"
  | "playing"
  | "paused"
  | "ended"
  | "error";

export type ChapterAction =
  | "render"
  | "retry"
  | "play"
  | "pause"
  | "resume";

export interface ChapterActionView {
  action: ChapterAction;
  label: string;
  disabled: boolean;
  busy: boolean;
  primary: boolean;
}

export interface ChapterHint {
  text: string;
  warning: boolean;
}

export interface ChapterProgressView {
  /** Null renders an indeterminate native progress bar. */
  value: number | null;
  max: number;
  label: string;
}

export interface ChapterPresentation {
  stateText: string;
  actions: ChapterActionView[];
  hint: ChapterHint | null;
  ariaBusy: boolean;
  progress: ChapterProgressView | null;
}

export interface ActiveChapter {
  bookPath: string;
  chapterIndex: number;
}

/**
 * Describes one chapter of a rendered book.
 *
 * `operation` is global: any operation disables the render/retry actions of
 * every chapter, but never the player.
 */
export function describeChapter(
  bookPath: string,
  chapter: ChapterView,
  operation: Operation,
  active: ActiveChapter | null,
  playback: PlaybackState,
): ChapterPresentation {
  const busy = isBusy(operation);
  const track = chapter.track;
  const duration = track ? formatTime(track.duration_ms) : "";
  const fragments = `${chapter.fragments_validated}/${chapter.fragments_total}`;
  const isActive =
    active?.bookPath === bookPath && active.chapterIndex === chapter.index;

  if (isRenderingChapter(operation, bookPath, chapter.index)) {
    return {
      stateText: "Preparando…",
      actions: [renderAction(chapter, true, true)],
      hint: null,
      ariaBusy: true,
      progress: operationProgress(operation),
    };
  }

  if (track && !track.available) {
    return {
      stateText: "Archivo no encontrado",
      actions: chapter.state === "ready" ? [] : [renderAction(chapter, busy, false)],
      hint: {
        text: "Vuelve a ensamblar el audiolibro.",
        warning: true,
      },
      ariaBusy: false,
      progress: null,
    };
  }

  if (!track) {
    if (chapter.state === "empty") {
      return {
        stateText: "Sin preparar",
        actions: [renderAction(chapter, busy, false)],
        hint: null,
        ariaBusy: false,
        progress: null,
      };
    }
    if (chapter.state === "partial") {
      return {
        stateText: `Incompleto · ${fragments}`,
        actions: [renderAction(chapter, busy, false)],
        hint: null,
        ariaBusy: false,
        progress: null,
      };
    }
    return {
      stateText: "Falta ensamblar",
      actions: [],
      hint: { text: "Usa Ensamblar audiolibro.", warning: false },
      ariaBusy: false,
      progress: null,
    };
  }

  const actions = [playAction(isActive, playback, track.resume_ms)];
  if (chapter.state !== "ready") {
    actions.push(renderAction(chapter, busy, false));
  }

  let stateText: string;
  if (isActive) {
    stateText = activeStateText(playback, duration);
  } else if (chapter.state === "ready") {
    stateText = `Listo para escuchar · ${duration}`;
  } else if (chapter.state === "partial") {
    stateText = `Incompleto · ${fragments}`;
  } else {
    stateText = "Sin preparar";
  }

  return {
    stateText,
    actions,
    hint:
      isActive && playback === "error"
        ? { text: "Pulsa Reproducir para reintentar.", warning: true }
        : null,
    ariaBusy: false,
    progress: null,
  };
}

/** Progress for the chapter being rendered, if any. */
export function operationProgress(
  operation: Operation,
): ChapterProgressView | null {
  return operation.kind === "rendering"
    ? progressView(operation.progress)
    : null;
}

export interface OutlineChapterPresentation {
  stateText: string;
  action: ChapterActionView;
  ariaBusy: boolean;
  progress: ChapterProgressView | null;
}

/**
 * Describes one chapter of an imported book that has no row in the library yet.
 * It keeps the same busy rules as `describeChapter`.
 */
export function describeOutlineChapter(
  bookPath: string,
  chapter: { index: number },
  operation: Operation,
): OutlineChapterPresentation {
  const rendering = isRenderingChapter(operation, bookPath, chapter.index);
  return {
    stateText: rendering ? "Preparando…" : "Pendiente de sintetizar",
    action: {
      action: "render",
      label: rendering ? "Preparando…" : "Renderizar capítulo",
      disabled: isBusy(operation),
      busy: rendering,
      primary: false,
    },
    ariaBusy: rendering,
    progress: rendering ? operationProgress(operation) : null,
  };
}

/** Human-readable label for the player line. */
export function playbackLabel(playback: PlaybackState): string {
  switch (playback) {
    case "loading":
      return "Cargando audio…";
    case "playing":
      return "Reproduciendo";
    case "paused":
      return "En pausa";
    case "ended":
      return "Terminado";
    case "error":
      return "Error de reproducción";
    default:
      return "Reproduciendo";
  }
}

function renderAction(
  chapter: ChapterView,
  disabled: boolean,
  busy: boolean,
): ChapterActionView {
  return {
    action: chapter.state === "empty" ? "render" : "retry",
    label: busy
      ? "Preparando…"
      : chapter.state === "empty"
        ? "Renderizar"
        : "Reintentar",
    disabled,
    busy,
    primary: false,
  };
}

function playAction(
  isActive: boolean,
  playback: PlaybackState,
  resumeMs: number | null,
): ChapterActionView {
  if (isActive) {
    if (playback === "loading") {
      return {
        action: "play",
        label: "Cargando…",
        disabled: true,
        busy: true,
        primary: true,
      };
    }
    if (playback === "playing") {
      return {
        action: "pause",
        label: "Pausar",
        disabled: false,
        busy: false,
        primary: true,
      };
    }
    if (playback === "paused") {
      return {
        action: "resume",
        label: "Reanudar",
        disabled: false,
        busy: false,
        primary: true,
      };
    }
  }

  const hasResume = !isActive && resumeMs !== null;
  return {
    action: hasResume ? "resume" : "play",
    label: hasResume ? "Reanudar" : "Reproducir",
    disabled: false,
    busy: false,
    primary: true,
  };
}

function activeStateText(playback: PlaybackState, duration: string): string {
  switch (playback) {
    case "loading":
      return "Cargando audio…";
    case "playing":
      return "Sonando";
    case "paused":
      return "En pausa";
    case "error":
      return "Error de reproducción";
    default:
      return `Listo para escuchar · ${duration}`;
  }
}

function progressView(progress: RenderProgress | null): ChapterProgressView {
  if (!progress || progress.total <= 0) {
    return {
      value: null,
      max: 1,
      label: "Preparando fragmentos…",
    };
  }
  return {
    value: progress.validated,
    max: progress.total,
    label: `${progress.validated} de ${progress.total} fragmentos`,
  };
}
