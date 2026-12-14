/*
 * siriwave 2.4.0 — MIT License
 * Copyright (c) 2020 Flavio Maria De Stefano
 * Full text in `licenses/MIT-siriwave.txt`.
 */

/**
 * Audio-reactive wave.
 *
 * The level comes from the real `<audio>` element through an `AnalyserNode`.
 * The `AudioContext` is created inside the first user gesture so the browser
 * does not suspend it, and `createMediaElementSource` runs only once per
 * element. The visual configuration is the one used by the mockup.
 */
import SiriWave from "siriwave";
import { levelFromTimeDomain } from "./level";

interface WaveOptions {
  audio: HTMLAudioElement;
  container: HTMLElement;
  player: HTMLElement;
}

export interface Wave {
  dispose(): void;
}

const COLORS = ["34,211,238", "167,139,250", "251,191,36"];
const SETTLE_MS = 1_500;

export function attachAudioWave({ audio, container, player }: WaveOptions): Wave {
  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
  let wave: SiriWave | null = null;
  let context: AudioContext | null = null;
  let analyser: AnalyserNode | null = null;
  let samples: Uint8Array<ArrayBuffer> | null = null;
  let frame = 0;
  let settle: number | null = null;
  let built = false;

  const build = (): void => {
    wave?.dispose();
    container.replaceChildren();
    width = container.clientWidth;
    wave = new SiriWave({
      container,
      style: "ios9",
      autostart: false,
      speed: 0.15,
      amplitude: 0,
      lerpSpeed: 0.25,
      ranges: { amplitude: [0.8, 2], width: [1, 3] },
      curveDefinition: [
        { color: "255,255,255", supportLine: true },
        ...COLORS.map((color) => ({ color })),
      ],
    });
    built = true;
  };

  const ensureAudio = (): void => {
    if (context) {
      return;
    }
    const AudioContextClass = window.AudioContext;
    if (!AudioContextClass) {
      return;
    }
    context = new AudioContextClass();
    const source = context.createMediaElementSource(audio);
    analyser = context.createAnalyser();
    analyser.fftSize = 2_048;
    source.connect(analyser);
    analyser.connect(context.destination);
    samples = new Uint8Array(analyser.fftSize);
  };

  const gesture = (): void => {
    ensureAudio();
    void context?.resume();
  };

  const ensureBuilt = (): void => {
    if (!built && !player.hidden && !reduced.matches) {
      build();
    }
  };

  const measure = (): number => {
    if (!analyser || !samples) {
      return 0;
    }
    analyser.getByteTimeDomainData(samples);
    return levelFromTimeDomain(samples);
  };

  const tick = (): void => {
    wave?.setAmplitude(measure() * 2);
    frame = window.requestAnimationFrame(tick);
  };

  const start = (): void => {
    if (reduced.matches) {
      return;
    }
    ensureBuilt();
    if (!wave) {
      return;
    }
    if (settle !== null) {
      window.clearTimeout(settle);
      settle = null;
    }
    wave.start();
    window.cancelAnimationFrame(frame);
    frame = window.requestAnimationFrame(tick);
  };

  const stop = (): void => {
    window.cancelAnimationFrame(frame);
    frame = 0;
    wave?.setAmplitude(0);
    if (settle !== null) {
      window.clearTimeout(settle);
    }
    settle = window.setTimeout(() => {
      wave?.stop();
      settle = null;
    }, SETTLE_MS);
  };

  window.addEventListener("pointerdown", gesture, { capture: true });
  window.addEventListener("keydown", gesture, { capture: true });

  const sync = (): void => {
    if (document.documentElement.hasAttribute("data-playing")) {
      start();
    } else {
      stop();
    }
  };

  const playerObserver = new MutationObserver(() => {
    ensureBuilt();
  });
  playerObserver.observe(player, { attributes: true, attributeFilter: ["hidden"] });
  ensureBuilt();

  const playObserver = new MutationObserver(sync);
  playObserver.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ["data-playing"],
  });

  let width = 0;
  const resizeObserver = new ResizeObserver(() => {
    const next = container.clientWidth;
    if (!built || reduced.matches || next === width) {
      return;
    }
    width = next;
    build();
    sync();
  });
  resizeObserver.observe(container);

  return {
    dispose() {
      playObserver.disconnect();
      playerObserver.disconnect();
      resizeObserver.disconnect();
      window.removeEventListener("pointerdown", gesture, { capture: true });
      window.removeEventListener("keydown", gesture, { capture: true });
      window.cancelAnimationFrame(frame);
      if (settle !== null) {
        window.clearTimeout(settle);
      }
      wave?.dispose();
      wave = null;
      void context?.close().catch(() => undefined);
      context = null;
    },
  };
}
