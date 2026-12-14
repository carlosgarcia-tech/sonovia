/**
 * "Cómo se genera la voz" window.
 *
 * This is the mockup's simulation view, wired to the real chapter title. It
 * never plays audio; it only draws the illustrative curves from `engine.ts`.
 */
import {
  energy,
  pitchAt,
  sample,
  segAt,
  timeline,
  type Segment,
  type VoiceTimeline,
} from "./engine";

export interface VoiceChapter {
  index: number;
  title: string;
}

interface VoiceViewOptions {
  /** The chapter the player is showing, or the selected book's first one. */
  chapter: () => VoiceChapter | null;
}

type Stage = "texto" | "fonemas" | "tono" | "espectro" | "onda";

const HELP: Record<Stage, string> = {
  texto:
    "El texto se limpia y se escribe como se dice: los números pasan a palabras y la puntuación marca pausas.",
  fonemas:
    "Cada palabra se convierte en sonidos. El punto marca el sonido acentuado y ‖ una pausa. Toca un sonido para saltar a él.",
  tono:
    "Se decide cuánto dura cada sonido y cómo sube o baja la voz. Los huecos son sonidos sin cuerdas vocales.",
  espectro:
    "Un modelo acústico predice qué frecuencias suenan en cada instante (abajo graves, arriba agudos). Aquí es una aproximación.",
  onda:
    "El vocoder convierte esas frecuencias en la señal de audio. Arriba la frase completa; abajo, 30 ms ampliados.",
};

const STAGES: Stage[] = ["texto", "fonemas", "tono", "espectro", "onda"];

function byId<T extends HTMLElement>(id: string, constructor: { new (): T }): T {
  const found = document.getElementById(id);
  if (!(found instanceof constructor)) {
    throw new Error(`Falta el elemento #${id} en la interfaz`);
  }
  return found;
}

export function createVoiceView({ chapter }: VoiceViewOptions): { bind(): void } {
  const dialog = byId("voz-sim", HTMLDialogElement);
  const canvas = byId("vozCanvas", HTMLCanvasElement);
  const chips = byId("vozChips", HTMLElement);
  const tabs = byId("vozTabs", HTMLElement);
  const help = byId("vozHelp", HTMLElement);
  const panel = byId("vozPanel", HTMLElement);
  const seekInput = byId("vozSeek", HTMLInputElement);
  const timeLabel = byId("vozTime", HTMLElement);
  const playButton = byId("vozPlay", HTMLButtonElement);
  const textInput = byId("vozText", HTMLInputElement);
  const rateInput = byId("vozRate", HTMLInputElement);
  const rateOutput = byId("vozRateOut", HTMLOutputElement);
  const pitchInput = byId("vozPitch", HTMLInputElement);
  const pitchOutput = byId("vozPitchOut", HTMLOutputElement);
  const deck = byId("deck", HTMLButtonElement);
  const close = byId("vozClose", HTMLButtonElement);
  const context = canvas.getContext("2d");
  const still = window.matchMedia("(prefers-reduced-motion: reduce)");

  const state: {
    line: VoiceTimeline | null;
    time: number;
    stage: Stage;
    frame: number;
    last: number;
    cache: { box: Box; colors: Colors; image: ImageData } | null;
  } = { line: null, time: 0, stage: "texto", frame: 0, last: 0, cache: null };

  interface Box {
    w: number;
    h: number;
  }
  interface Colors {
    ink: string;
    ac: string;
  }

  if (!context) {
    return { bind() {} };
  }
  const paintContext = context;

  const base = (): number => Number(pitchInput.value);
  const colors = (): Colors => {
    const style = window.getComputedStyle(dialog);
    return {
      ink: style.color,
      ac: style.getPropertyValue("--ac").trim() || style.color,
    };
  };

  function makeChip(content: Node | string, at: number, className = ""): HTMLButtonElement {
    const button = document.createElement("button");
    button.type = "button";
    if (className) {
      button.className = className;
    }
    button.dataset.at = String(at);
    if (typeof content === "string") {
      button.textContent = content;
    } else {
      button.append(content);
    }
    return button;
  }

  const wordStart = (index: number): number =>
    state.line?.segs.find((segment) => segment.word === index)?.start ?? 0;

  function textChips(): DocumentFragment {
    const fragment = document.createDocumentFragment();
    if (!state.line) return fragment;
    state.line.words.forEach((word, index) => {
      const wrap = document.createElement("span");
      const strong = document.createElement("b");
      strong.textContent = word;
      const small = document.createElement("small");
      small.textContent = `palabra ${index + 1}`;
      wrap.className = "voz-word";
      wrap.append(strong, small);
      fragment.append(makeChip(wrap, wordStart(index), "voz-word"));
    });
    return fragment;
  }

  function phoneChips(): DocumentFragment {
    const fragment = document.createDocumentFragment();
    if (!state.line) return fragment;
    for (const segment of state.line.segs) {
      fragment.append(makeChip(`${segment.p}${segment.stressed ? " •" : ""}`, segment.start));
    }
    return fragment;
  }

  function markChips(): void {
    if (!state.line) return;
    const segment = segAt(state.line, state.time);
    const current =
      state.stage === "texto" ? segment?.word : state.line.segs.indexOf(segment as Segment);
    [...chips.children].forEach((element, index) => {
      element.setAttribute("aria-current", String(index === current));
    });
  }

  function fit(): Box {
    const rect = canvas.getBoundingClientRect();
    const ratio = window.devicePixelRatio || 1;
    canvas.width = Math.max(1, rect.width * ratio);
    canvas.height = Math.max(1, rect.height * ratio);
    paintContext.setTransform(ratio, 0, 0, ratio, 0, 0);
    return { w: rect.width, h: rect.height };
  }

  const xOf = (time: number, width: number): number =>
    8 + (width - 16) * (time / (state.line?.total || 1));

  function labels(box: Box, theme: Colors): void {
    if (!state.line) return;
    paintContext.fillStyle = theme.ink;
    paintContext.font = "600 11px system-ui";
    paintContext.textAlign = "center";
    for (const segment of state.line.segs) {
      const x = xOf(segment.start + segment.dur / 2, box.w);
      if (xOf(segment.start + segment.dur, box.w) - xOf(segment.start, box.w) > 7) {
        paintContext.fillText(segment.p, x, box.h - 6);
      }
    }
  }

  function playhead(box: Box, theme: Colors): void {
    paintContext.strokeStyle = theme.ink;
    paintContext.lineWidth = 2;
    paintContext.beginPath();
    paintContext.moveTo(xOf(state.time, box.w), 4);
    paintContext.lineTo(xOf(state.time, box.w), box.h - 20);
    paintContext.stroke();
  }

  function drawPitch(box: Box, theme: Colors): void {
    if (!state.line) return;
    const top = base() * 1.8;
    const y = (frequency: number): number =>
      box.h - 26 - ((box.h - 48) * (frequency - base() * 0.6)) / (top - base() * 0.6);
    state.line.segs.forEach((segment, index) => {
      paintContext.globalAlpha = index % 2 ? 0.06 : 0.14;
      paintContext.fillStyle = theme.ink;
      paintContext.fillRect(
        xOf(segment.start, box.w),
        4,
        xOf(segment.start + segment.dur, box.w) - xOf(segment.start, box.w),
        box.h - 24,
      );
    });
    paintContext.globalAlpha = 1;
    paintContext.fillStyle = theme.ac;
    for (let x = 8; x < box.w - 8; x += 2) {
      const frequency = pitchAt(
        state.line,
        ((x - 8) / (box.w - 16)) * state.line.total,
        base(),
      );
      if (frequency) {
        paintContext.fillRect(x, y(frequency) - 2, 2.5, 4);
      }
    }
    const frequency = pitchAt(state.line, state.time, base());
    paintContext.fillStyle = theme.ink;
    paintContext.font = "600 12px system-ui";
    paintContext.textAlign = "left";
    paintContext.fillText(frequency ? `${Math.round(frequency)} Hz` : "sin tono", 12, 16);
  }

  const hzOfMel = (mel: number): number => 700 * (10 ** (mel / 2595) - 1);
  const MEL_TOP = 2840;
  const BANDS = 48;

  function drawSpectrum(box: Box, theme: Colors): void {
    if (!state.line) return;
    const rowHeight = (box.h - 28) / BANDS;
    paintContext.fillStyle = theme.ac;
    for (let x = 8; x < box.w - 8; x += 3) {
      const time = ((x - 8) / (box.w - 16)) * state.line.total;
      const segment = segAt(state.line, time);
      if (!segment) continue;
      const progress = (time - segment.start) / segment.dur;
      for (let band = 0; band < BANDS; band += 1) {
        paintContext.globalAlpha = Math.min(
          1,
          energy(segment, progress, hzOfMel((MEL_TOP * (band + 0.5)) / BANDS)),
        );
        paintContext.fillRect(x, box.h - 22 - (band + 1) * rowHeight, 3, rowHeight + 0.5);
      }
    }
    paintContext.globalAlpha = 1;
  }

  interface WaveArea {
    x: number;
    w: number;
    mid: number;
    amp: number;
  }

  function trace(area: WaveArea, from: number, span: number): void {
    if (!state.line) return;
    paintContext.beginPath();
    for (let x = area.x; x < area.x + area.w; x += 1) {
      let low = 0;
      let high = 0;
      for (let index = 0; index < 8; index += 1) {
        const value = sample(
          state.line,
          from + (span * (x - area.x + index / 8)) / area.w,
          base(),
        );
        low = Math.min(low, value);
        high = Math.max(high, value);
      }
      paintContext.moveTo(x + 0.5, area.mid - high * area.amp);
      paintContext.lineTo(x + 0.5, area.mid - low * area.amp + 0.8);
    }
    paintContext.stroke();
  }

  function drawWaveZoom(box: Box, theme: Colors): void {
    if (!state.line) return;
    const area: WaveArea = { x: 8, w: box.w - 16, mid: box.h * 0.73, amp: box.h * 0.2 };
    const span = 0.03;
    const from = Math.max(0, Math.min(state.line.total - span, state.time - span / 2));
    paintContext.strokeStyle = theme.ac;
    paintContext.lineWidth = 1.5;
    paintContext.beginPath();
    for (let x = 0; x <= area.w; x += 1) {
      const value = sample(state.line, from + (span * x) / area.w, base());
      paintContext.lineTo(area.x + x, area.mid - value * area.amp);
    }
    paintContext.stroke();
    paintContext.fillStyle = theme.ink;
    paintContext.font = "600 11px system-ui";
    paintContext.textAlign = "left";
    paintContext.fillText("Ampliación: 30 ms", 10, box.h * 0.5);
  }

  function drawWave(box: Box, theme: Colors): void {
    paintContext.strokeStyle = theme.ink;
    paintContext.lineWidth = 1;
    trace({ x: 8, w: box.w - 16, mid: box.h * 0.22, amp: box.h * 0.18 }, 0, state.line?.total ?? 0);
  }

  const paintStage: Partial<Record<Stage, (box: Box, theme: Colors) => void>> = {
    tono: drawPitch,
    espectro: drawSpectrum,
    onda: drawWave,
  };

  function background(): void {
    const box = fit();
    const theme = colors();
    paintStage[state.stage]?.(box, theme);
    if (state.stage === "espectro") {
      labels(box, theme);
    }
    state.cache = {
      box,
      colors: theme,
      image: paintContext.getImageData(0, 0, canvas.width, canvas.height),
    };
  }

  function drawCanvas(): void {
    if (!state.cache || state.stage === "tono") {
      background();
    }
    if (!state.cache) return;
    const { box, colors: theme, image } = state.cache;
    paintContext.putImageData(image, 0, 0);
    if (state.stage === "tono") {
      labels(box, theme);
    }
    if (state.stage === "onda") {
      drawWaveZoom(box, theme);
      paintContext.fillStyle = theme.ink;
      paintContext.fillRect(xOf(state.time, box.w), 4, 2, box.h * 0.4);
    } else {
      playhead(box, theme);
    }
  }

  function paint(): void {
    const total = state.line?.total ?? 0;
    seekInput.value = String(total ? (state.time / total) * 1_000 : 0);
    timeLabel.textContent = `${state.time.toFixed(1)} / ${total.toFixed(1)} s`;
    seekInput.setAttribute("aria-valuetext", timeLabel.textContent);
    if (paintStage[state.stage] && total) {
      drawCanvas();
    } else {
      markChips();
    }
  }

  function render(): void {
    const draws = Boolean(paintStage[state.stage]);
    state.cache = null;
    canvas.hidden = !draws;
    chips.hidden = draws;
    chips.replaceChildren(
      draws ? document.createDocumentFragment() : state.stage === "texto" ? textChips() : phoneChips(),
    );
    help.textContent = HELP[state.stage];
    canvas.setAttribute("aria-label", `${HELP[state.stage]} Gráfica simulada.`);
    paint();
  }

  function select(stage: Stage): void {
    state.stage = stage;
    for (const button of tabs.querySelectorAll<HTMLElement>("[role=tab]")) {
      const active = button.dataset.stage === stage;
      button.setAttribute("aria-selected", String(active));
      button.tabIndex = active ? 0 : -1;
    }
    panel.setAttribute("aria-labelledby", `tab-${stage}`);
    render();
  }

  function rebuild(): void {
    const ratio = state.line?.total ? state.time / state.line.total : 0;
    state.line = timeline(textInput.value, Number(rateInput.value));
    state.time = ratio * state.line.total;
    rateOutput.textContent = `${Number(rateInput.value).toFixed(1)}×`;
    pitchOutput.textContent = `${base()} Hz`;
    if (!state.line.total) {
      stop();
    }
    render();
  }

  function stop(): void {
    window.cancelAnimationFrame(state.frame);
    state.frame = 0;
    playButton.textContent = "Reproducir";
  }

  function frame(now: number): void {
    if (!state.line) return;
    state.time = Math.min(state.line.total, state.time + Math.max(0, now - state.last) / 1_000);
    state.last = now;
    paint();
    state.frame =
      state.time < state.line.total ? window.requestAnimationFrame(frame) : (stop(), 0);
  }

  function play(): void {
    if (!state.line?.total) return;
    if (state.time >= state.line.total) {
      state.time = 0;
    }
    state.last = performance.now();
    playButton.textContent = "Pausar";
    state.frame = window.requestAnimationFrame(frame);
  }

  const seek = (time: number): void => {
    stop();
    state.time = Math.max(0, Math.min(state.line?.total ?? 0, time));
    paint();
  };

  function open(): void {
    const rect = deck.getBoundingClientRect();
    dialog.style.setProperty(
      "--from",
      `${rect.left + rect.width / 2}px ${rect.top + rect.height / 2}px`,
    );
    if (!textInput.value) {
      const current = chapter();
      textInput.value = current
        ? `Capítulo ${current.index}: ${current.title}.`
        : "Capítulo 1. La voz lee el texto del libro.";
    }
    dialog.showModal();
    state.time = 0;
    rebuild();
    select(state.stage);
    if (!still.matches) {
      play();
    }
  }

  return {
    bind() {
      deck.addEventListener("click", open);
      close.addEventListener("click", () => dialog.close());
      dialog.addEventListener("close", stop);
      dialog.addEventListener("click", (event) => {
        if (event.target === dialog) {
          dialog.close();
        }
      });
      playButton.addEventListener("click", () => (state.frame ? stop() : play()));
      seekInput.addEventListener("input", () =>
        seek((Number(seekInput.value) / 1_000) * (state.line?.total ?? 0)),
      );
      textInput.addEventListener("input", () => {
        stop();
        state.time = 0;
        rebuild();
      });
      rateInput.addEventListener("input", rebuild);
      pitchInput.addEventListener("input", rebuild);
      tabs.addEventListener("click", (event) => {
        const button = (event.target as Element | null)?.closest<HTMLElement>("[role=tab]");
        if (button) {
          select(button.dataset.stage as Stage);
        }
      });
      tabs.addEventListener("keydown", (event) => {
        const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
        if (!step) return;
        const all = [...tabs.children] as HTMLElement[];
        const next = all[(all.indexOf(event.target as HTMLElement) + step + all.length) % all.length];
        if (next) {
          select(next.dataset.stage as Stage);
          next.focus();
        }
      });
      chips.addEventListener("click", (event) => {
        const button = (event.target as Element | null)?.closest<HTMLElement>("[data-at]");
        if (button) {
          seek(Number(button.dataset.at));
        }
      });
      const scrub = (event: PointerEvent): void => {
        const rect = canvas.getBoundingClientRect();
        seek(
          ((event.clientX - rect.left - 8) / (rect.width - 16)) * (state.line?.total ?? 0),
        );
      };
      canvas.addEventListener("pointerdown", (event) => {
        canvas.setPointerCapture(event.pointerId);
        scrub(event);
      });
      canvas.addEventListener("pointermove", (event) => {
        if (canvas.hasPointerCapture(event.pointerId)) {
          scrub(event);
        }
      });
      window.addEventListener("resize", () => {
        if (dialog.open) {
          state.cache = null;
          paint();
        }
      });
    },
  };
}

export { STAGES };
