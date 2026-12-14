/**
 * Previous/next rules for the player.
 *
 * "Anterior" restarts the current chapter unless the listener is still in the
 * first five seconds, in which case it moves to the previous chapter that has
 * audio. Skipping ignores chapters that are not assembled yet.
 */
export interface NavigationChapter {
  /** One-based chapter number used by the shell. */
  index: number;
  /** Whether the chapter already has a playable track. */
  hasAudio: boolean;
}

export const RESTART_WINDOW_MS = 5_000;

export type PreviousTarget = { kind: "restart" } | { kind: "chapter"; index: number };

function previousWithAudio(
  currentIndex: number,
  chapters: readonly NavigationChapter[],
): NavigationChapter | null {
  const position = chapters.findIndex((chapter) => chapter.index === currentIndex);
  if (position <= 0) {
    return null;
  }
  for (let cursor = position - 1; cursor >= 0; cursor -= 1) {
    if (chapters[cursor]?.hasAudio) {
      return chapters[cursor] ?? null;
    }
  }
  return null;
}

function nextWithAudio(
  currentIndex: number,
  chapters: readonly NavigationChapter[],
): NavigationChapter | null {
  const position = chapters.findIndex((chapter) => chapter.index === currentIndex);
  if (position < 0) {
    return null;
  }
  for (let cursor = position + 1; cursor < chapters.length; cursor += 1) {
    if (chapters[cursor]?.hasAudio) {
      return chapters[cursor] ?? null;
    }
  }
  return null;
}

/** What "Anterior" should do, or null when the button must be disabled. */
export function previousTarget(
  positionMs: number,
  currentIndex: number,
  chapters: readonly NavigationChapter[],
): PreviousTarget | null {
  if (positionMs > RESTART_WINDOW_MS) {
    return { kind: "restart" };
  }
  const previous = previousWithAudio(currentIndex, chapters);
  return previous ? { kind: "chapter", index: previous.index } : null;
}

/** Chapter "Siguiente" should jump to, or null when disabled. */
export function nextTarget(
  currentIndex: number,
  chapters: readonly NavigationChapter[],
): NavigationChapter | null {
  return nextWithAudio(currentIndex, chapters);
}
