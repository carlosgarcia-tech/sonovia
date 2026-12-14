/**
 * Appearance panel and persisted visual preferences.
 *
 * Everything is derived from `mockup.html`: the theme catalogue, the sliders,
 * the custom-theme colours and the per-book cover. The only deliberate change
 * is storage validation, so a corrupt `sonovia-ui` value cannot break start-up,
 * and `FileReader.readAsDataURL`, so the CSP never needs `blob:`.
 */
import { bookHue } from "./book-cover";
import { createParticles, type Particles } from "./particles";
import {
  THEMES,
  isThemeId,
  themeDefinition,
  themesByGroup,
  type ParticleMode,
  type ThemeId,
} from "./themes";

export interface CustomColors {
  bg: string;
  gl: string;
  ink: string;
  ac: string;
  ac2: string;
  aura: string;
}

export interface Settings {
  theme: ThemeId;
  acc: number | null;
  blur: number;
  tint: number;
  rad: number | null;
  dim: number;
  wblur: number;
  refract: boolean;
  fxon: boolean;
  tilt: boolean;
  wall: string;
  custom: CustomColors | null;
  fxmode: ParticleMode | null;
  chars: Record<string, string>;
  covers: Record<string, string>;
  charSize: number;
  charOp: number;
}

export const STORAGE_KEY = "sonovia-ui";

const COLOR_KEYS: readonly (keyof CustomColors)[] = [
  "bg",
  "gl",
  "ink",
  "ac",
  "ac2",
  "aura",
];

/** Whether this browser supports the liquid refraction filter. */
export function prefersRefraction(userAgent: string): boolean {
  return /Chrome|Edg/.test(userAgent);
}

export function defaultSettings(refract = false): Settings {
  return {
    theme: "matte",
    acc: null,
    blur: 22,
    tint: 10,
    rad: null,
    dim: 45,
    wblur: 0,
    refract,
    fxon: true,
    tilt: true,
    wall: "",
    custom: null,
    fxmode: null,
    chars: {},
    covers: {},
    charSize: 80,
    charOp: 100,
  };
}

function clamp(value: unknown, min: number, max: number, fallback: number): number {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    return fallback;
  }
  return Math.min(max, Math.max(min, value));
}

function optionalClamp(value: unknown, min: number, max: number): number | null {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    return null;
  }
  return Math.min(max, Math.max(min, value));
}

function stringMap(value: unknown): Record<string, string> {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return {};
  }
  const result: Record<string, string> = {};
  for (const [key, item] of Object.entries(value)) {
    if (typeof item === "string" && item.startsWith("data:image/")) {
      result[key] = item;
    }
  }
  return result;
}

function customColors(value: unknown): CustomColors | null {
  if (typeof value !== "object" || value === null) {
    return null;
  }
  const source = value as Record<string, unknown>;
  const result = {} as CustomColors;
  for (const key of COLOR_KEYS) {
    const item = source[key];
    if (typeof item !== "string" || !/^#[0-9a-f]{6}$/i.test(item)) {
      return null;
    }
    result[key] = item;
  }
  return result;
}

/**
 * Merges any stored value over the defaults.
 *
 * Unknown themes fall back to matte, out-of-range numbers are clamped and
 * malformed custom colours or images are dropped instead of tainting the UI.
 */
export function normalizeSettings(raw: unknown, fallback: Settings): Settings {
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) {
    return { ...fallback };
  }
  const value = raw as Record<string, unknown>;
  const theme = isThemeId(value.theme) ? value.theme : fallback.theme;
  const fxmode =
    typeof value.fxmode === "string" &&
    ["ki", "petal", "rain", "fly", "star", "feather", "spark", "goldstar"].includes(value.fxmode)
      ? (value.fxmode as ParticleMode)
      : null;
  return {
    theme,
    acc: optionalClamp(value.acc, 0, 360),
    blur: clamp(value.blur, 0, 50, fallback.blur),
    tint: clamp(value.tint, 0, 35, fallback.tint),
    rad: optionalClamp(value.rad, 6, 36),
    dim: clamp(value.dim, 0, 85, fallback.dim),
    wblur: clamp(value.wblur, 0, 24, fallback.wblur),
    refract: typeof value.refract === "boolean" ? value.refract : fallback.refract,
    fxon: typeof value.fxon === "boolean" ? value.fxon : fallback.fxon,
    tilt: typeof value.tilt === "boolean" ? value.tilt : fallback.tilt,
    wall: typeof value.wall === "string" && value.wall.startsWith("data:image/") ? value.wall : "",
    custom: customColors(value.custom),
    fxmode,
    chars: stringMap(value.chars),
    covers: stringMap(value.covers),
    charSize: clamp(value.charSize, 30, 100, fallback.charSize),
    charOp: clamp(value.charOp, 20, 100, fallback.charOp),
  };
}

/** Reads the stored settings, tolerating missing, corrupt or partial values. */
export function loadSettings(
  storage: Pick<Storage, "getItem">,
  fallback: Settings = defaultSettings(),
): Settings {
  let raw: unknown = null;
  try {
    raw = JSON.parse(storage.getItem(STORAGE_KEY) ?? "null");
  } catch {
    raw = null;
  }
  return normalizeSettings(raw, fallback);
}

/** Writes the settings; storage failures (private mode, quota) are ignored. */
export function saveSettings(
  storage: Pick<Storage, "setItem">,
  settings: Settings,
): void {
  try {
    storage.setItem(STORAGE_KEY, JSON.stringify(settings));
  } catch {
    // A full or blocked storage must not break the interface.
  }
}

interface Elements {
  root: HTMLElement;
  drawer: HTMLElement;
  scrim: HTMLElement;
  open: HTMLButtonElement;
  close: HTMLButtonElement;
  themes: HTMLElement;
  hue: HTMLInputElement;
  hueValue: HTMLElement;
  blur: HTMLInputElement;
  tint: HTMLInputElement;
  rad: HTMLInputElement;
  dim: HTMLInputElement;
  wblur: HTMLInputElement;
  charSize: HTMLInputElement;
  charOpacity: HTMLInputElement;
  refract: HTMLInputElement;
  fxon: HTMLInputElement;
  tilt: HTMLInputElement;
  fxMode: HTMLSelectElement;
  reset: HTMLButtonElement;
  character: HTMLInputElement;
  characterClear: HTMLButtonElement;
  cover: HTMLInputElement;
  coverClear: HTMLButtonElement;
  wallpaper: HTMLInputElement;
  wallpaperClear: HTMLButtonElement;
  customBg: HTMLInputElement;
  customGl: HTMLInputElement;
  customInk: HTMLInputElement;
  customAc: HTMLInputElement;
  customAc2: HTMLInputElement;
  customAura: HTMLInputElement;
  char: HTMLElement;
  charImage: HTMLImageElement;
  book: HTMLElement;
  front: HTMLElement;
  canvas: HTMLCanvasElement;
}

function get<T extends HTMLElement>(id: string, constructor: { new (): T }): T {
  const found = document.getElementById(id);
  if (!(found instanceof constructor)) {
    throw new Error(`Falta el elemento #${id} en la interfaz`);
  }
  return found;
}

function hexColor(color: string, under = "#000"): string {
  const canvas = document.createElement("canvas");
  canvas.width = 1;
  canvas.height = 1;
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (!context) {
    return "#000000";
  }
  context.clearRect(0, 0, 1, 1);
  if (under) {
    context.fillStyle = under;
    context.fillRect(0, 0, 1, 1);
  }
  context.fillStyle = color;
  context.fillRect(0, 0, 1, 1);
  const data = context.getImageData(0, 0, 1, 1).data;
  return `#${[...data]
    .slice(0, 3)
    .map((channel) => channel.toString(16).padStart(2, "0"))
    .join("")}`;
}

function luminance(color: string): number {
  const value = Number.parseInt(color.slice(1), 16);
  return (0.299 * (value >> 16) + 0.587 * ((value >> 8) & 255) + 0.114 * (value & 255)) / 255;
}

function readFileAsDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.addEventListener("load", () => {
      if (typeof reader.result === "string") {
        resolve(reader.result);
      } else {
        reject(new Error("No se pudo leer la imagen."));
      }
    });
    reader.addEventListener("error", () => reject(reader.error ?? new Error("No se pudo leer la imagen.")));
    reader.readAsDataURL(file);
  });
}

async function shrinkImage(file: File, max: number, type: "image/webp" | "image/jpeg", quality: number): Promise<string> {
  const source = await readFileAsDataUrl(file);
  const image = await new Promise<HTMLImageElement>((resolve, reject) => {
    const element = new Image();
    element.addEventListener("load", () => resolve(element));
    element.addEventListener("error", () => reject(new Error("La imagen no es válida.")));
    element.src = source;
  });
  const scale = Math.min(1, max / Math.max(image.width, image.height));
  const canvas = document.createElement("canvas");
  canvas.width = image.width * scale;
  canvas.height = image.height * scale;
  canvas.getContext("2d")?.drawImage(image, 0, 0, canvas.width, canvas.height);
  return canvas.toDataURL(type, quality);
}

export class Appearance {
  private readonly elements: Elements;
  private readonly storage: Pick<Storage, "getItem" | "setItem">;
  private readonly particles: Particles;
  private settings: Settings;
  private currentBook: string | null = null;

  constructor(storage: Pick<Storage, "getItem" | "setItem"> = window.localStorage) {
    this.storage = storage;
    this.settings = loadSettings(
      storage,
      defaultSettings(prefersRefraction(navigator.userAgent)),
    );
    this.elements = {
      root: document.documentElement,
      drawer: get("drawer", HTMLElement),
      scrim: get("scrim", HTMLElement),
      open: get("openUI", HTMLButtonElement),
      close: get("closeUI", HTMLButtonElement),
      themes: get("themes", HTMLElement),
      hue: get("hue", HTMLInputElement),
      hueValue: get("hv", HTMLElement),
      blur: get("blur", HTMLInputElement),
      tint: get("tint", HTMLInputElement),
      rad: get("rad", HTMLInputElement),
      dim: get("dim", HTMLInputElement),
      wblur: get("wblur", HTMLInputElement),
      charSize: get("chs", HTMLInputElement),
      charOpacity: get("cho", HTMLInputElement),
      refract: get("refract", HTMLInputElement),
      fxon: get("fxon", HTMLInputElement),
      tilt: get("tilt", HTMLInputElement),
      fxMode: get("fxm", HTMLSelectElement),
      reset: get("reset", HTMLButtonElement),
      character: get("ch", HTMLInputElement),
      characterClear: get("chx", HTMLButtonElement),
      cover: get("cv", HTMLInputElement),
      coverClear: get("cvx", HTMLButtonElement),
      wallpaper: get("wp", HTMLInputElement),
      wallpaperClear: get("wpx", HTMLButtonElement),
      customBg: get("cbg", HTMLInputElement),
      customGl: get("cgl", HTMLInputElement),
      customInk: get("cink", HTMLInputElement),
      customAc: get("cac", HTMLInputElement),
      customAc2: get("cac2", HTMLInputElement),
      customAura: get("caura", HTMLInputElement),
      char: get("char", HTMLElement),
      charImage: document.querySelector<HTMLImageElement>("#char img") ?? new Image(),
      book: get("book", HTMLElement),
      front: document.querySelector<HTMLElement>("#book .front") ?? document.createElement("div"),
      canvas: get("fx", HTMLCanvasElement),
    };
    this.particles = createParticles(this.elements.canvas, () => this.currentHue());
    this.elements.drawer.inert = true;
  }

  start(): void {
    this.bind();
    this.apply();
    this.sync();
  }

  /** Whether "Libro 3D con el mouse" is enabled. */
  tiltEnabled(): boolean {
    return this.settings.tilt;
  }

  /** Updates the book used for the cover and its stable 3D tint. */
  setBook(path: string): void {
    this.currentBook = path;
    this.elements.book.style.setProperty("--bh", String(bookHue(path)));
    this.drawCover();
  }

  private currentHue(): number {
    return this.settings.acc ?? themeDefinition(this.settings.theme).hue;
  }

  private get root(): HTMLElement {
    return this.elements.root;
  }

  private bind(): void {
    const { elements } = this;
    this.buildThemes();
    elements.open.addEventListener("click", () => this.setOpen(true));
    elements.close.addEventListener("click", () => this.setOpen(false));
    elements.scrim.addEventListener("click", () => this.setOpen(false));
    window.addEventListener("keydown", (event) => {
      if (event.key === "Escape") {
        this.setOpen(false);
      }
    });

    elements.themes.addEventListener("click", (event) => {
      const button = (event.target as Element | null)?.closest<HTMLElement>(".th");
      const key = button?.dataset.k;
      if (!key || !isThemeId(key)) {
        return;
      }
      this.swap(() => {
        if (key === "custom" && !this.settings.custom) {
          this.settings.custom = this.currentColors();
        }
        this.settings.theme = key;
        this.settings.acc = null;
        this.settings.rad = null;
        this.apply();
        this.sync();
        this.save();
      });
    });

    const numbers: Array<[HTMLInputElement, "acc" | "blur" | "tint" | "rad" | "dim" | "wblur" | "charSize" | "charOp"]> = [
      [elements.hue, "acc"],
      [elements.blur, "blur"],
      [elements.tint, "tint"],
      [elements.rad, "rad"],
      [elements.dim, "dim"],
      [elements.wblur, "wblur"],
      [elements.charSize, "charSize"],
      [elements.charOpacity, "charOp"],
    ];
    for (const [input, key] of numbers) {
      input.addEventListener("input", () => {
        this.settings[key] = Number(input.value);
        this.apply();
        this.save();
      });
    }

    for (const [input, key] of [
      [elements.refract, "refract"],
      [elements.fxon, "fxon"],
      [elements.tilt, "tilt"],
    ] as const) {
      input.addEventListener("change", () => {
        this.settings[key] = input.checked;
        this.apply();
        this.save();
      });
    }

    elements.fxMode.addEventListener("change", () => {
      this.settings.fxmode = (elements.fxMode.value || null) as ParticleMode | null;
      this.apply();
      this.save();
    });

    elements.wallpaper.addEventListener("change", () => {
      const file = elements.wallpaper.files?.[0];
      if (!file) return;
      void shrinkImage(file, 1920, "image/jpeg", 0.82)
        .then((data) => {
          this.settings.wall = data;
          this.apply();
          this.save();
        })
        .catch(() => undefined);
    });
    elements.wallpaperClear.addEventListener("click", () => {
      this.settings.wall = "";
      this.apply();
      this.save();
    });

    const swatches: Array<[HTMLInputElement, keyof CustomColors]> = [
      [elements.customBg, "bg"],
      [elements.customGl, "gl"],
      [elements.customInk, "ink"],
      [elements.customAc, "ac"],
      [elements.customAc2, "ac2"],
      [elements.customAura, "aura"],
    ];
    for (const [input, key] of swatches) {
      input.addEventListener("input", () => {
        if (this.settings.theme !== "custom") {
          this.settings.custom = this.currentColors();
          this.settings.theme = "custom";
        }
        if (this.settings.custom) {
          this.settings.custom[key] = input.value;
        }
        this.settings.acc = null;
        this.apply();
        this.sync();
        this.save();
      });
    }

    elements.character.addEventListener("change", () => {
      const file = elements.character.files?.[0];
      if (!file) return;
      void shrinkImage(file, 1100, "image/webp", 0.88)
        .then((data) => {
          this.settings.chars[this.settings.theme] = data;
          this.apply();
          this.save();
        })
        .catch(() => undefined);
    });
    elements.characterClear.addEventListener("click", () => {
      delete this.settings.chars[this.settings.theme];
      this.apply();
      this.save();
    });

    elements.cover.addEventListener("change", () => {
      const file = elements.cover.files?.[0];
      if (!file || !this.currentBook) return;
      void shrinkImage(file, 640, "image/webp", 0.88)
        .then((data) => {
          if (!this.currentBook) return;
          this.settings.covers[this.currentBook] = data;
          this.drawCover();
          this.save();
        })
        .catch(() => undefined);
    });
    elements.coverClear.addEventListener("click", () => {
      if (this.currentBook) {
        delete this.settings.covers[this.currentBook];
        this.drawCover();
        this.save();
      }
    });

    elements.reset.addEventListener("click", () => {
      this.swap(() => {
        this.settings = defaultSettings(prefersRefraction(navigator.userAgent));
        this.apply();
        this.sync();
        this.save();
      });
    });
  }

  private buildThemes(): void {
    const container = this.elements.themes;
    container.replaceChildren();
    for (const group of themesByGroup()) {
      const label = document.createElement("div");
      label.className = "tg";
      label.textContent = group.label;
      container.append(label);
      for (const id of group.themes) {
        const definition = THEMES[id];
        const button = document.createElement("button");
        button.type = "button";
        button.className = "th";
        button.dataset.k = id;
        button.setAttribute("aria-pressed", String(id === this.settings.theme));
        const swatch = document.createElement("i");
        const colors = this.swatch(id);
        swatch.style.background = `linear-gradient(90deg,${colors[0]} 40%,${colors[1]} 40% 70%,${colors[2]} 70%)`;
        swatch.style.boxShadow = `0 0 0 1px ${definition.swatch[3] ?? "#8886"} inset`;
        button.append(swatch, document.createTextNode(definition.name));
        container.append(button);
      }
    }
  }

  private swatch(id: ThemeId): string[] {
    if (id === "custom") {
      const custom = this.settings.custom;
      return custom ? [custom.bg, custom.gl, custom.ac] : ["#222", "#3a3a3a", "#9a9a9a"];
    }
    return [...THEMES[id].swatch];
  }

  private updateCustomSwatch(): void {
    const button = this.elements.themes.querySelector<HTMLElement>(".th[data-k=custom] i");
    if (!button) return;
    const colors = this.swatch("custom");
    button.style.background = `linear-gradient(90deg,${colors[0]} 40%,${colors[1]} 40% 70%,${colors[2]} 70%)`;
  }

  private setOpen(open: boolean): void {
    if (open) {
      this.root.dataset.open = "";
    } else {
      delete this.root.dataset.open;
    }
    this.elements.drawer.inert = !open;
  }

  private swap(change: () => void): void {
    const documentWithTransition = document as Document & {
      startViewTransition?: (callback: () => void) => unknown;
    };
    if (
      documentWithTransition.startViewTransition &&
      !window.matchMedia("(prefers-reduced-motion: reduce)").matches
    ) {
      documentWithTransition.startViewTransition(change);
    } else {
      change();
    }
  }

  private currentColors(): CustomColors {
    const style = window.getComputedStyle(this.root);
    const value = (name: string): string => style.getPropertyValue(name).trim();
    const background = hexColor(value("--bg"));
    const aura = value("--aura");
    return {
      bg: background,
      gl: hexColor(value("--gl"), background),
      ink: hexColor(value("--ink")),
      ac: hexColor(value("--ac")),
      ac2: hexColor(value("--ac2")),
      aura: !aura || aura === "transparent" ? hexColor(value("--ac")) : hexColor(aura),
    };
  }

  private apply(): void {
    const settings = this.settings;
    if (!isThemeId(settings.theme)) {
      settings.theme = "matte";
    }
    const theme = themeDefinition(settings.theme);
    const style = this.root.style;
    this.root.dataset.theme = settings.theme;
    const light = Boolean(
      theme.light || (settings.theme === "custom" && settings.custom && luminance(settings.custom.bg) > 0.6),
    );
    if (light) {
      this.root.dataset.light = "";
    } else {
      delete this.root.dataset.light;
    }
    style.setProperty("--blur", `${settings.blur}px`);
    style.setProperty("--tint", String(settings.tint / 100));
    if (settings.rad === null) {
      style.removeProperty("--rad");
    } else {
      style.setProperty("--rad", `${settings.rad}px`);
    }
    if (settings.acc === null) {
      style.removeProperty("--ac");
      style.removeProperty("--ac2");
    } else {
      style.setProperty("--ac", `oklch(.76 .16 ${settings.acc})`);
      style.setProperty("--ac2", `oklch(.7 .17 ${settings.acc + 40})`);
    }
    for (const name of [
      "--bg",
      "--gl",
      "--bt",
      "--bc",
      "--ink",
      "--mut",
      "--on",
      "--sel",
      "--selb",
      "--aura",
      "--trk",
    ]) {
      style.removeProperty(name);
    }
    if (settings.theme === "custom" && settings.custom) {
      const custom = settings.custom;
      const mix = (first: string, second: string, percent: number): string =>
        `color-mix(in oklab,${first} ${percent}%,${second})`;
      style.setProperty("--bg", custom.bg);
      style.setProperty("--gl", custom.gl);
      style.setProperty("--bt", mix(custom.ink, custom.gl, 12));
      style.setProperty("--bc", mix(custom.ink, custom.gl, 22));
      style.setProperty("--trk", mix(custom.ink, custom.gl, 20));
      style.setProperty("--ink", custom.ink);
      style.setProperty("--mut", mix(custom.ink, custom.bg, 62));
      style.setProperty("--on", luminance(custom.ac) > 0.55 ? "#111" : "#fff");
      style.setProperty("--sel", mix(custom.ac, custom.gl, 24));
      style.setProperty("--selb", custom.ac);
      style.setProperty("--aura", `${custom.aura}99`);
      if (settings.acc === null) {
        style.setProperty("--ac", custom.ac);
        style.setProperty("--ac2", custom.ac2);
      }
    }
    style.setProperty("--dim", String(settings.dim / 100));
    style.setProperty("--wblur", `${settings.wblur}px`);
    if (settings.wall) {
      style.setProperty("--wall", `url("${settings.wall}")`);
      this.root.dataset.wall = "";
    } else {
      style.removeProperty("--wall");
      delete this.root.dataset.wall;
    }
    this.root.classList.toggle("refract", settings.refract);
    this.elements.hueValue.textContent =
      settings.acc === null ? "(del tema)" : `${Math.round(settings.acc)}°`;
    this.particles.set(settings.fxon ? (settings.fxmode ?? theme.fx) : "none");
    this.drawCharacter();
  }

  private drawCharacter(): void {
    const source = this.settings.chars[this.settings.theme] ?? themeDefinition(this.settings.theme).character;
    if (source) {
      this.root.dataset.char = "";
      this.elements.charImage.src = source;
    } else {
      delete this.root.dataset.char;
    }
    this.root.style.setProperty("--cs", String(this.settings.charSize));
    this.root.style.setProperty("--co", String(this.settings.charOp / 100));
  }

  private drawCover(): void {
    const cover = this.currentBook ? this.settings.covers[this.currentBook] : undefined;
    this.elements.front.classList.toggle("has", Boolean(cover));
    this.elements.front.style.setProperty("--cv", cover ? `url("${cover}")` : "none");
    this.root.style.setProperty("--lbl", cover ? `url("${cover}")` : "var(--ac)");
  }

  private sync(): void {
    for (const button of this.elements.themes.querySelectorAll<HTMLElement>(".th")) {
      button.setAttribute("aria-pressed", String(button.dataset.k === this.settings.theme));
    }
    const theme = themeDefinition(this.settings.theme);
    const inputs: Array<[HTMLInputElement, number | null]> = [
      [this.elements.hue, this.settings.acc ?? theme.hue],
      [this.elements.blur, this.settings.blur],
      [this.elements.tint, this.settings.tint],
      [this.elements.rad, this.settings.rad ?? 18],
      [this.elements.dim, this.settings.dim],
      [this.elements.wblur, this.settings.wblur],
      [this.elements.charSize, this.settings.charSize],
      [this.elements.charOpacity, this.settings.charOp],
    ];
    for (const [input, value] of inputs) {
      input.value = String(value ?? 0);
    }
    this.elements.refract.checked = this.settings.refract;
    this.elements.fxon.checked = this.settings.fxon;
    this.elements.tilt.checked = this.settings.tilt;
    const colors = this.currentColors();
    const swatches: Array<[HTMLInputElement, keyof CustomColors]> = [
      [this.elements.customBg, "bg"],
      [this.elements.customGl, "gl"],
      [this.elements.customInk, "ink"],
      [this.elements.customAc, "ac"],
      [this.elements.customAc2, "ac2"],
      [this.elements.customAura, "aura"],
    ];
    for (const [input, key] of swatches) {
      input.value = colors[key];
    }
    this.elements.fxMode.value = this.settings.fxmode ?? "";
    this.updateCustomSwatch();
  }

  private save(): void {
    saveSettings(this.storage, this.settings);
  }
}
