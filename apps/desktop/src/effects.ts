/**
 * Specular highlight, book tilt and character parallax from `mockup.html`.
 *
 * The visual targets are pure functions so the angles can be tested without a
 * browser. The effect itself only runs while the window is visible, and it
 * leaves the book at its resting angle when "Libro 3D con el mouse" is off.
 */

export interface TiltTarget {
  /** Rotation around the X axis, in degrees. */
  x: number;
  /** Rotation around the Y axis, in degrees. */
  y: number;
}

/** Book angle for a pointer at the given fraction of the stage. */
export function stageTilt(xFraction: number, yFraction: number): TiltTarget {
  return {
    x: -8 - (yFraction - 0.5) * 40,
    y: -28 + (xFraction - 0.5) * 70,
  };
}

/** Player angle for a pointer at the given fraction of the panel. */
export function playerTilt(xFraction: number, yFraction: number): TiltTarget {
  return {
    x: -((yFraction - 0.5) * 7),
    y: (xFraction - 0.5) * 7,
  };
}

interface EffectElements {
  book: HTMLElement;
  stage: HTMLElement;
  player: HTMLElement;
  character: HTMLElement;
}

interface EffectOptions extends EffectElements {
  /** Whether the user kept "Libro 3D con el mouse" enabled. */
  enabled: () => boolean;
}

export interface Effects {
  dispose(): void;
}

/** Starts the pointer effects; returns a disposer for tests and teardown. */
export function createEffects({
  enabled,
  book,
  stage,
  player,
  character,
}: EffectOptions): Effects {
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    return { dispose() {} };
  }

  let targetX = -8;
  let targetY = -28;
  let currentX = -8;
  let currentY = -28;
  let globalX = 0;
  let globalY = 0;
  let characterX = 0;
  let characterY = 0;
  let frame = 0;

  const glass = (event: PointerEvent): void => {
    const surface = (event.target as Element | null)?.closest?.(".glass");
    if (!(surface instanceof HTMLElement)) {
      return;
    }
    const rect = surface.getBoundingClientRect();
    surface.style.setProperty("--mx", `${event.clientX - rect.left}px`);
    surface.style.setProperty("--my", `${event.clientY - rect.top}px`);
  };

  const track = (event: PointerEvent): void => {
    globalX = event.clientX / window.innerWidth - 0.5;
    globalY = event.clientY / window.innerHeight - 0.5;
  };

  const enterStage = (event: PointerEvent): void => {
    if (!enabled()) {
      return;
    }
    const rect = stage.getBoundingClientRect();
    const tilt = stageTilt(
      (event.clientX - rect.left) / rect.width,
      (event.clientY - rect.top) / rect.height,
    );
    targetX = tilt.x;
    targetY = tilt.y;
  };

  const leaveStage = (): void => {
    targetX = -8;
    targetY = -28;
  };

  const enterPlayer = (event: PointerEvent): void => {
    if (!enabled()) {
      return;
    }
    const rect = player.getBoundingClientRect();
    const tilt = playerTilt(
      (event.clientX - rect.left) / rect.width,
      (event.clientY - rect.top) / rect.height,
    );
    player.style.setProperty("--prx", `${tilt.x}deg`);
    player.style.setProperty("--pry", `${tilt.y}deg`);
  };

  const leavePlayer = (): void => {
    player.style.setProperty("--prx", "0deg");
    player.style.setProperty("--pry", "0deg");
  };

  const tick = (): void => {
    currentX += (targetX - currentX) * 0.09;
    currentY += (targetY - currentY) * 0.09;
    if (Math.abs(targetX - currentX) + Math.abs(targetY - currentY) > 0.02) {
      book.style.setProperty("--rx", `${currentX}deg`);
      book.style.setProperty("--ry", `${currentY}deg`);
    }
    if (document.documentElement.hasAttribute("data-char")) {
      characterX += (globalX * -22 - characterX) * 0.06;
      characterY += (globalY * -10 - characterY) * 0.06;
      character.style.transform = `translate3d(${characterX}px,${characterY}px,0)`;
    }
    frame = window.requestAnimationFrame(tick);
  };

  document.addEventListener("pointermove", glass);
  document.addEventListener("pointermove", track);
  stage.addEventListener("pointermove", enterStage);
  stage.addEventListener("pointerleave", leaveStage);
  player.addEventListener("pointermove", enterPlayer);
  player.addEventListener("pointerleave", leavePlayer);
  frame = window.requestAnimationFrame(tick);

  return {
    dispose() {
      window.cancelAnimationFrame(frame);
      document.removeEventListener("pointermove", glass);
      document.removeEventListener("pointermove", track);
      stage.removeEventListener("pointermove", enterStage);
      stage.removeEventListener("pointerleave", leaveStage);
      player.removeEventListener("pointermove", enterPlayer);
      player.removeEventListener("pointerleave", leavePlayer);
    },
  };
}
