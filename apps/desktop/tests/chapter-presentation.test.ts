import { describe, expect, it } from "vitest";

import {
  describeChapter,
  describeOutlineChapter,
  operationProgress,
  playbackLabel,
  type PlaybackState,
} from "../src/chapter-presentation";
import type { Operation } from "../src/operation";
import type { ChapterTrack, ChapterView } from "../src/types";

const BOOK = "/libros/a.epub";
const idle: Operation = { kind: "idle" };
const active = { bookPath: BOOK, chapterIndex: 1 };

function chapter(overrides: Partial<ChapterView> = {}): ChapterView {
  return {
    index: 1,
    id: "c1",
    title: "Uno",
    level: 1,
    fragments_total: 2,
    fragments_validated: 0,
    state: "empty",
    profile: null,
    track: null,
    ...overrides,
  };
}

function track(overrides: Partial<ChapterTrack> = {}): ChapterTrack {
  return {
    index: 1,
    title: "Uno",
    file: "/audio/uno.mp3",
    duration_ms: 12_000,
    bytes: 1_024,
    resume_ms: null,
    available: true,
    ...overrides,
  };
}

describe("describeChapter", () => {
  it("asks to render an empty chapter", () => {
    const view = describeChapter(BOOK, chapter(), idle, null, "idle");
    expect(view.stateText).toBe("Sin preparar");
    expect(view.actions).toHaveLength(1);
    expect(view.actions[0]).toMatchObject({
      action: "render",
      label: "Renderizar",
      disabled: false,
      busy: false,
    });
  });

  it("asks to retry an incomplete chapter", () => {
    const view = describeChapter(
      BOOK,
      chapter({ state: "partial", fragments_total: 12, fragments_validated: 5 }),
      idle,
      null,
      "idle",
    );
    expect(view.stateText).toBe("Incompleto · 5/12");
    expect(view.actions[0]).toMatchObject({
      action: "retry",
      label: "Reintentar",
    });
  });

  it("points to assembly when fragments are ready but there is no track", () => {
    const view = describeChapter(
      BOOK,
      chapter({ state: "ready", fragments_total: 2, fragments_validated: 2 }),
      idle,
      null,
      "idle",
    );
    expect(view.stateText).toBe("Falta ensamblar");
    expect(view.actions).toHaveLength(0);
    expect(view.hint).toEqual({
      text: "Usa Ensamblar audiolibro.",
      warning: false,
    });
  });

  it("offers play and retry when a partial chapter has audio", () => {
    const view = describeChapter(
      BOOK,
      chapter({
        state: "partial",
        fragments_total: 12,
        fragments_validated: 5,
        track: track(),
      }),
      idle,
      null,
      "idle",
    );
    expect(view.stateText).toBe("Incompleto · 5/12");
    expect(view.actions.map((action) => action.label)).toEqual([
      "Reproducir",
      "Reintentar",
    ]);
  });

  it("offers resume when the track has a mark", () => {
    const view = describeChapter(
      BOOK,
      chapter({
        state: "ready",
        fragments_total: 2,
        fragments_validated: 2,
        track: track({ resume_ms: 7_000 }),
      }),
      idle,
      null,
      "idle",
    );
    expect(view.stateText).toBe("Listo para escuchar · 0:12");
    expect(view.actions[0]).toMatchObject({
      action: "resume",
      label: "Reanudar",
    });
  });

  it("shows playing, paused, loading and ended states for the active chapter", () => {
    const ready = chapter({
      state: "ready",
      fragments_total: 2,
      fragments_validated: 2,
      track: track({ resume_ms: 7_000 }),
    });
    const cases: Array<[PlaybackState, string, string, boolean]> = [
      ["playing", "Sonando", "Pausar", false],
      ["paused", "En pausa", "Reanudar", false],
      ["loading", "Cargando audio…", "Cargando…", true],
      ["ended", "Listo para escuchar · 0:12", "Reproducir", false],
    ];
    for (const [playback, stateText, label, disabled] of cases) {
      const view = describeChapter(BOOK, ready, idle, active, playback);
      expect(view.stateText).toBe(stateText);
      expect(view.actions[0]).toMatchObject({ label, disabled });
    }
  });

  it("marks the rendering chapter as busy", () => {
    const operation: Operation = {
      kind: "rendering",
      bookPath: BOOK,
      chapterIndex: 1,
      progress: {
        total: 12,
        validated: 7,
        pending: 5,
        percent: 58,
        newValidated: 2,
        remainingMs: null,
      },
    };
    const view = describeChapter(
      BOOK,
      chapter({ state: "partial", fragments_total: 12, fragments_validated: 7 }),
      operation,
      null,
      "idle",
    );
    expect(view.stateText).toBe("Preparando…");
    expect(view.ariaBusy).toBe(true);
    expect(view.actions[0]).toMatchObject({
      label: "Preparando…",
      disabled: true,
      busy: true,
    });
    expect(view.progress).toEqual({
      value: 7,
      max: 12,
      label: "7 de 12 fragmentos",
    });
  });

  it("keeps an indeterminate bar before the total is known", () => {
    const operation: Operation = {
      kind: "rendering",
      bookPath: BOOK,
      chapterIndex: 1,
      progress: null,
    };
    const view = describeChapter(BOOK, chapter(), operation, null, "idle");
    expect(view.progress).toEqual({
      value: null,
      max: 1,
      label: "Preparando fragmentos…",
    });
  });

  it("disables render actions of every chapter during another operation", () => {
    const operation: Operation = {
      kind: "assembling",
      bookPath: BOOK,
    };
    const view = describeChapter(
      BOOK,
      chapter({
        state: "partial",
        fragments_total: 12,
        fragments_validated: 5,
        track: track(),
      }),
      operation,
      null,
      "idle",
    );
    expect(view.actions[0]).toMatchObject({ label: "Reproducir", disabled: false });
    expect(view.actions[1]).toMatchObject({
      label: "Reintentar",
      disabled: true,
      busy: false,
    });
  });

  it("reports a missing file without playback", () => {
    const view = describeChapter(
      BOOK,
      chapter({
        state: "ready",
        fragments_total: 2,
        fragments_validated: 2,
        track: track({ available: false }),
      }),
      idle,
      null,
      "idle",
    );
    expect(view.stateText).toBe("Archivo no encontrado");
    expect(view.actions).toHaveLength(0);
    expect(view.hint).toEqual({
      text: "Vuelve a ensamblar el audiolibro.",
      warning: true,
    });
  });
});

describe("operationProgress", () => {
  it("is null outside a render", () => {
    expect(operationProgress(idle)).toBeNull();
    expect(operationProgress({ kind: "assembling", bookPath: BOOK })).toBeNull();
  });
});

describe("describeOutlineChapter", () => {
  it("labels every imported chapter as pending", () => {
    const view = describeOutlineChapter(BOOK, { index: 2 }, idle);
    expect(view.stateText).toBe("Pendiente de sintetizar");
    expect(view.action).toMatchObject({
      action: "render",
      label: "Renderizar capítulo",
      disabled: false,
      busy: false,
    });
    expect(view.progress).toBeNull();
  });

  it("marks the rendering chapter and blocks the others", () => {
    const operation: Operation = {
      kind: "rendering",
      bookPath: BOOK,
      chapterIndex: 2,
      progress: {
        total: 4,
        validated: 1,
        pending: 3,
        percent: 25,
        newValidated: 1,
        remainingMs: null,
      },
    };
    const rendering = describeOutlineChapter(BOOK, { index: 2 }, operation);
    expect(rendering.stateText).toBe("Preparando…");
    expect(rendering.ariaBusy).toBe(true);
    expect(rendering.action).toMatchObject({
      label: "Preparando…",
      disabled: true,
      busy: true,
    });
    expect(rendering.progress).toEqual({
      value: 1,
      max: 4,
      label: "1 de 4 fragmentos",
    });

    const other = describeOutlineChapter(BOOK, { index: 1 }, operation);
    expect(other.stateText).toBe("Pendiente de sintetizar");
    expect(other.ariaBusy).toBe(false);
    expect(other.action).toMatchObject({
      label: "Renderizar capítulo",
      disabled: true,
      busy: false,
    });
  });
});

describe("playbackLabel", () => {
  it("translates every playback state", () => {
    expect(playbackLabel("loading")).toBe("Cargando audio…");
    expect(playbackLabel("playing")).toBe("Reproduciendo");
    expect(playbackLabel("paused")).toBe("En pausa");
    expect(playbackLabel("ended")).toBe("Terminado");
    expect(playbackLabel("error")).toBe("Error de reproducción");
    expect(playbackLabel("idle")).toBe("Reproduciendo");
  });
});
