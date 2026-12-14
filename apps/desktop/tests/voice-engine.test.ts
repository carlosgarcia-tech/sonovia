import { describe, expect, it } from "vitest";

import {
  energy,
  normalize,
  numberWords,
  phonemes,
  pitchAt,
  sample,
  segAt,
  timeline,
  voiced,
} from "../src/voice-sim/engine";

describe("numberWords", () => {
  it("spells the numbers used by the example phrase", () => {
    expect(numberWords(0)).toBe("cero");
    expect(numberWords(21)).toBe("veintiuno");
    expect(numberWords(42)).toBe("cuarenta y dos");
    expect(numberWords(100)).toBe("cien");
    expect(numberWords(101)).toBe("ciento uno");
    expect(numberWords(1_000)).toBe("mil");
    expect(numberWords(2_500)).toBe("dos mil quinientos");
  });
});

describe("normalize", () => {
  it("turns digits into words and drops unsupported symbols", () => {
    expect(normalize("Capítulo 7: ¡Hola!")).toBe("capítulo siete: hola!");
  });
});

describe("phonemes", () => {
  it("applies the Spanish rules from the mockup", () => {
    expect(phonemes("chico").map((phone) => phone.p)).toEqual(["tʃ", "i", "k", "o"]);
    expect(phonemes("guerra").map((phone) => phone.p)).toEqual(["g", "e", "r", "a"]);
    expect(phonemes("queso").map((phone) => phone.p)).toEqual(["k", "e", "s", "o"]);
  });

  it("marks one stressed sound", () => {
    expect(phonemes("casa").filter((phone) => phone.stressed)).toHaveLength(1);
  });
});

describe("timeline", () => {
  it("builds ordered segments and a total duration", () => {
    const line = timeline("Hola, mundo.");
    expect(line.segs.length).toBeGreaterThan(5);
    expect(line.total).toBeGreaterThan(0);
    expect(line.segs[0]?.start).toBe(0);
    expect(line.segs.at(-1)?.word).toBe(line.words.length - 1);
  });

  it("keeps punctuation pauses between words", () => {
    const line = timeline("Sí. No.");
    expect(line.segs.some((segment) => segment.kind === "pause")).toBe(true);
  });

  it("returns an empty timeline for empty text", () => {
    const line = timeline("   ");
    expect(line.segs).toEqual([]);
    expect(line.total).toBe(0);
    expect(segAt(line, 0)).toBeUndefined();
  });

  it("shortens the total when the rate goes up", () => {
    const slow = timeline("Una frase de prueba.", 1);
    const fast = timeline("Una frase de prueba.", 1.5);
    expect(fast.total).toBeLessThan(slow.total);
  });
});

describe("synthesis curves", () => {
  const line = timeline("La voz suena.");
  const vowel = line.segs.find((segment) => segment.kind === "vowel");

  it("only gives pitch to voiced sounds", () => {
    expect(vowel).toBeDefined();
    if (vowel) {
      expect(pitchAt(line, vowel.start + vowel.dur / 2, 170)).toBeGreaterThan(100);
    }
    expect(pitchAt(timeline(""), 0, 170)).toBe(0);
    const pause = line.segs.find((segment) => segment.kind === "pause");
    if (pause) {
      expect(pitchAt(line, pause.start + pause.dur / 2, 170)).toBe(0);
    }
  });

  it("recognises voiced segments", () => {
    expect(voiced(vowel)).toBe(true);
    expect(voiced(undefined)).toBe(false);
  });

  it("keeps energy and samples inside their ranges", () => {
    if (!vowel) return;
    for (let progress = 0; progress <= 1; progress += 0.1) {
      const value = energy(vowel, progress, 800);
      expect(value).toBeGreaterThanOrEqual(0);
      expect(value).toBeLessThanOrEqual(1);
    }
    for (let time = 0; time < line.total; time += 0.01) {
      const value = sample(line, time, 170);
      expect(value).toBeGreaterThanOrEqual(-1);
      expect(value).toBeLessThanOrEqual(1);
      expect(Number.isFinite(value)).toBe(true);
    }
  });
});
