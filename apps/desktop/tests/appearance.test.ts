import { describe, expect, it } from "vitest";

import {
  STORAGE_KEY,
  defaultSettings,
  loadSettings,
  normalizeSettings,
  saveSettings,
} from "../src/appearance";

const storageWith = (value: string | null): Pick<Storage, "getItem"> => ({
  getItem: (key: string) => (key === STORAGE_KEY ? value : null),
});

describe("loadSettings", () => {
  it("uses the defaults when nothing is stored", () => {
    expect(loadSettings(storageWith(null))).toEqual(defaultSettings());
  });

  it("survives corrupt JSON", () => {
    expect(loadSettings(storageWith("{not json"))).toEqual(defaultSettings());
  });

  it("survives a stored value that is not an object", () => {
    expect(loadSettings(storageWith("42"))).toEqual(defaultSettings());
    expect(loadSettings(storageWith("null"))).toEqual(defaultSettings());
  });

  it("keeps valid preferences", () => {
    const stored = JSON.stringify({
      theme: "sakura",
      blur: 30,
      tint: 20,
      rad: 24,
      dim: 60,
      wblur: 8,
      refract: false,
      fxon: false,
      tilt: false,
      charSize: 55,
      charOp: 70,
    });
    const settings = loadSettings(storageWith(stored));
    expect(settings).toMatchObject({
      theme: "sakura",
      blur: 30,
      tint: 20,
      rad: 24,
      dim: 60,
      wblur: 8,
      refract: false,
      fxon: false,
      tilt: false,
      charSize: 55,
      charOp: 70,
    });
  });
});

describe("normalizeSettings", () => {
  const fallback = defaultSettings(true);

  it("falls back to matte for an unknown theme", () => {
    expect(normalizeSettings({ theme: "does-not-exist" }, fallback).theme).toBe("matte");
  });

  it("clamps sliders to their real range", () => {
    const settings = normalizeSettings(
      { blur: 900, tint: -4, dim: 300, wblur: 99, charSize: 1, charOp: 500 },
      fallback,
    );
    expect(settings.blur).toBe(50);
    expect(settings.tint).toBe(0);
    expect(settings.dim).toBe(85);
    expect(settings.wblur).toBe(24);
    expect(settings.charSize).toBe(30);
    expect(settings.charOp).toBe(100);
  });

  it("drops malformed custom colours", () => {
    const settings = normalizeSettings(
      { custom: { bg: "red", gl: "#123456", ink: "#123456", ac: "#123456", ac2: "#123456", aura: "#123456" } },
      fallback,
    );
    expect(settings.custom).toBeNull();
  });

  it("keeps a complete custom theme", () => {
    const custom = {
      bg: "#101010",
      gl: "#202020",
      ink: "#eeeeee",
      ac: "#ff8800",
      ac2: "#88ff00",
      aura: "#ff8800",
    };
    expect(normalizeSettings({ theme: "custom", custom }, fallback).custom).toEqual(custom);
  });

  it("does not accept blobs as images", () => {
    const settings = normalizeSettings(
      {
        wall: "blob:https://example/1",
        chars: { matte: "blob:https://example/2", sakura: "data:image/png;base64,AA" },
        covers: { "/book.epub": "javascript:alert(1)" },
      },
      fallback,
    );
    expect(settings.wall).toBe("");
    expect(settings.chars).toEqual({ sakura: "data:image/png;base64,AA" });
    expect(settings.covers).toEqual({});
  });

  it("accepts the default refraction and persists it", () => {
    expect(normalizeSettings({}, fallback).refract).toBe(true);
  });
});

describe("saveSettings", () => {
  it("writes the settings as JSON", () => {
    let written = "";
    saveSettings({ setItem: (_key: string, value: string) => (written = value) }, defaultSettings());
    expect(JSON.parse(written)).toMatchObject({ theme: "matte" });
  });

  it("ignores a storage failure", () => {
    expect(() =>
      saveSettings(
        {
          setItem: () => {
            throw new Error("quota");
          },
        },
        defaultSettings(),
      ),
    ).not.toThrow();
  });
});
