import { describe, expect, it } from "vitest";

import { bookHue } from "../src/book-cover";
import { THEMES, isThemeId, themeDefinition, themesByGroup } from "../src/themes";

describe("theme catalogue", () => {
  it("contains the 28 themes of the mockup", () => {
    expect(Object.keys(THEMES)).toHaveLength(28);
    expect(isThemeId("custom")).toBe(true);
    expect(isThemeId("not-a-theme")).toBe(false);
  });

  it("groups every theme exactly once", () => {
    const grouped = themesByGroup().flatMap((group) => group.themes);
    expect(grouped.sort()).toEqual(Object.keys(THEMES).sort());
  });

  it("exposes the definition and hue of a theme", () => {
    const theme = themeDefinition("cyber");
    expect(theme.name.length).toBeGreaterThan(0);
    expect(theme.hue).toBeGreaterThanOrEqual(0);
    expect(theme.hue).toBeLessThan(360);
  });
});

describe("bookHue", () => {
  it("keeps the same tint for the same path", () => {
    expect(bookHue("/libros/relato.epub")).toBe(bookHue("/libros/relato.epub"));
  });

  it("stays inside the hue range and differs between books", () => {
    const first = bookHue("/libros/relato.epub");
    const second = bookHue("/libros/otro.epub");
    for (const hue of [first, second]) {
      expect(hue).toBeGreaterThanOrEqual(0);
      expect(hue).toBeLessThan(360);
    }
    expect(first).not.toBe(second);
  });
});
