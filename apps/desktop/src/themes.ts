/**
 * Theme catalogue copied from `mockup.html`.
 *
 * The visual definition itself lives in `styles/themes.css`; this module only
 * carries what the Apariencia panel needs: label, group, swatch, default hue,
 * particle effect and, optionally, a bundled character image.
 */
export type ThemeGroup =
  | "base"
  | "manga"
  | "anime"
  | "db"
  | "futbol"
  | "cine"
  | "editor"
  | "mine";

export interface ThemeDefinition {
  /** Group used to keep the picker in the same order as the mockup. */
  group: ThemeGroup;
  /** Name shown on the theme button. */
  name: string;
  /** Default accent hue in degrees. */
  hue: number;
  /** Default particle effect. */
  fx: ParticleMode | "none";
  /** Swatch colours for the theme button, as CSS colours. */
  swatch: readonly string[];
  /** Whether the theme is light and needs dark text. */
  light?: boolean;
  /** Optional bundled character image. */
  character?: string;
}

export type ParticleMode =
  | "none"
  | "ki"
  | "petal"
  | "rain"
  | "fly"
  | "star"
  | "feather"
  | "spark"
  | "goldstar";

export type ThemeId =
  | "matte"
  | "liquid"
  | "brutal"
  | "bosque"
  | "manga"
  | "mcolor"
  | "mnight"
  | "shojo"
  | "sakura"
  | "neon"
  | "dn"
  | "magia"
  | "dandan"
  | "kny"
  | "cyber"
  | "aot"
  | "jjk"
  | "op"
  | "naruto"
  | "dbz"
  | "ssj"
  | "ui"
  | "fcb"
  | "rm"
  | "hp"
  | "vscode"
  | "intellij"
  | "custom";

export const THEMES: Readonly<Record<ThemeId, ThemeDefinition>> = {
  matte: { group: "base", name: "Negro mate", hue: 45, fx: "none", swatch: ["#0e0e10", "#17171a", "#f2a373"] },
  liquid: { group: "base", name: "Cristal líquido", hue: 55, fx: "star", swatch: ["#0d0b12", "#3a3346", "#e8a46a"] },
  brutal: { group: "base", name: "Papel brutal", hue: 265, fx: "none", light: true, swatch: ["#f5f2ea", "#dfe4f4", "#2f5bff", "#111"] },
  bosque: { group: "base", name: "Bosque", hue: 145, fx: "fly", swatch: ["#0f1a14", "#17261d", "#9be37a"] },
  manga: { group: "manga", name: "Manga", hue: 0, fx: "none", light: true, swatch: ["#fff", "#000", "#bbb", "#000"] },
  mcolor: { group: "manga", name: "Manga color", hue: 0, fx: "none", light: true, swatch: ["#fff6dc", "#ffe14d", "#e8212b", "#111"] },
  mnight: { group: "manga", name: "Manga noche", hue: 0, fx: "star", swatch: ["#0a0a0a", "#f5f5f5", "#3a3a3a", "#f2f2f2"] },
  shojo: { group: "manga", name: "Shōjo", hue: 340, fx: "petal", light: true, swatch: ["#fff3f6", "#ffd5e2", "#e0407a"] },
  sakura: { group: "manga", name: "Sakura", hue: 350, fx: "petal", swatch: ["#1b121d", "#2a1b2e", "#ff8fb8"] },
  neon: { group: "manga", name: "Neón Tokio", hue: 330, fx: "rain", swatch: ["#07070d", "#10101c", "#00f0ff"] },
  dn: { group: "anime", name: "Death Note", hue: 355, fx: "feather", swatch: ["#0d0d0f", "#e6dac6", "#b22222", "#4e4e54"] },
  magia: { group: "anime", name: "Mushoku Tensei", hue: 210, fx: "star", light: true, swatch: ["#d9c39a", "#1e4d7b", "#38bdf8", "#b8860b"] },
  dandan: { group: "anime", name: "Dandadan", hue: 330, fx: "ki", swatch: ["#140a24", "#ff2a85", "#00f5ff", "#fcee09"] },
  kny: { group: "anime", name: "Demon Slayer", hue: 345, fx: "petal", swatch: ["#16263b", "#f4ecd8", "#1b6b4a", "#9e2a2b"] },
  cyber: { group: "anime", name: "Edgerunners", hue: 190, fx: "rain", swatch: ["#070b12", "#0a101a", "#fcee0a", "#00f0ff"] },
  aot: { group: "anime", name: "Attack on Titan", hue: 35, fx: "none", light: true, swatch: ["#c8b99b", "#e3d5b8", "#2e4736", "#5c3a21"] },
  jjk: { group: "anime", name: "Jujutsu Kaisen", hue: 275, fx: "ki", swatch: ["#0a0912", "#161522", "#7b2cbf", "#38bdf8"] },
  op: { group: "anime", name: "One Piece", hue: 38, fx: "none", light: true, swatch: ["#1e88e5", "#f3e5c8", "#a62626", "#6f4526"] },
  naruto: { group: "anime", name: "Naruto", hue: 26, fx: "petal", light: true, swatch: ["#f4ead5", "#fbf6ea", "#f97316", "#1e3a5f"] },
  dbz: { group: "db", name: "Dragon Ball Z", hue: 48, fx: "ki", swatch: ["#0b132b", "#0f2341", "#ffd700", "#f97316"] },
  ssj: { group: "db", name: "Super Saiyan", hue: 95, fx: "ki", swatch: ["#07101f", "#0d2238", "#ffb300", "#38c4ff"] },
  ui: { group: "db", name: "Ultra Instinto", hue: 275, fx: "ki", swatch: ["#0b0d12", "#141821", "#c9d3ea"] },
  fcb: { group: "futbol", name: "FC Barcelona", hue: 45, fx: "goldstar", swatch: ["#0b1b3d", "#a50044", "#edbb00", "#004d98"] },
  rm: { group: "futbol", name: "Real Madrid CF", hue: 45, fx: "goldstar", light: true, swatch: ["#f8f9fa", "#0a2240", "#c5a059"] },
  hp: { group: "cine", name: "Harry Potter", hue: 42, fx: "spark", swatch: ["#111322", "#efe4ca", "#7a1c24", "#c9a255"] },
  vscode: { group: "editor", name: "VS Code", hue: 250, fx: "none", swatch: ["#1f1f1f", "#181818", "#0078d4"] },
  intellij: { group: "editor", name: "IntelliJ", hue: 260, fx: "none", swatch: ["#1e1f22", "#2b2d30", "#3574f0"] },
  custom: { group: "mine", name: "Mi tema", hue: 200, fx: "none", swatch: [] },
};

export const THEME_GROUPS: Readonly<Record<ThemeGroup, string>> = {
  base: "Base",
  manga: "Manga",
  anime: "Anime",
  db: "Dragon Ball",
  futbol: "Fútbol",
  cine: "Cine y Literatura",
  editor: "Editor de código",
  mine: "Tuyo",
};

export const THEME_ORDER: readonly ThemeGroup[] = [
  "base",
  "manga",
  "anime",
  "db",
  "futbol",
  "cine",
  "editor",
  "mine",
];

/** Returns the catalogue entry or the matte fallback. */
export function themeDefinition(id: string): ThemeDefinition {
  return (THEMES as Record<string, ThemeDefinition>)[id] ?? THEMES.matte;
}

/** True when `value` is a known theme id. */
export function isThemeId(value: unknown): value is ThemeId {
  return typeof value === "string" && value in THEMES;
}

/** Themes grouped in catalogue order, ready for the picker. */
export function themesByGroup(): Array<{ group: ThemeGroup; label: string; themes: ThemeId[] }> {
  return THEME_ORDER.map((group) => ({
    group,
    label: THEME_GROUPS[group],
    themes: (Object.keys(THEMES) as ThemeId[]).filter((id) => THEMES[id].group === group),
  }));
}
