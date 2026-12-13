import { describe, expect, it } from "vitest";

import { ENGINE_OPTIONS, engineLabel, voiceSummary } from "../src/engine";

describe("engineLabel", () => {
  it("names both engines", () => {
    expect(engineLabel("edge")).toBe("En línea (Edge)");
    expect(engineLabel("local")).toBe("Sin conexión (CPU)");
  });

  it("offers exactly the two supported engines", () => {
    expect(ENGINE_OPTIONS.map((option) => option.value)).toEqual(["edge", "local"]);
  });
});

describe("voiceSummary", () => {
  it("stays empty before a chapter is rendered", () => {
    expect(voiceSummary(null)).toBe("");
  });

  it("names the Edge voice used by the chapter", () => {
    expect(
      voiceSummary({
        engine: "edge",
        voice_es: "es-MX-DaliaNeural",
        voice_en: "en-US-AvaMultilingualNeural",
      }),
    ).toBe("En línea (Edge) · es-MX-DaliaNeural / en-US-AvaMultilingualNeural");
  });

  it("names the offline voices used by the chapter", () => {
    expect(
      voiceSummary({
        engine: "local",
        voice_es: "es_MX-claude-high",
        voice_en: "en_US-libritts_r-medium",
      }),
    ).toBe("Sin conexión (CPU) · es_MX-claude-high / en_US-libritts_r-medium");
  });

  it("does not repeat a single voice", () => {
    expect(
      voiceSummary({
        engine: "local",
        voice_es: "es_MX-claude-high",
        voice_en: "es_MX-claude-high",
      }),
    ).toBe("Sin conexión (CPU) · es_MX-claude-high");
  });

  it("falls back to the engine for legacy audio without a stored voice", () => {
    expect(
      voiceSummary({ engine: "edge", voice_es: null, voice_en: null }),
    ).toBe("En línea (Edge)");
  });
});
