import { describe, expect, it } from "vitest";

import { levelFromTimeDomain } from "../src/level";

const samples = (...values: number[]): Uint8Array => Uint8Array.from(values);

describe("levelFromTimeDomain", () => {
  it("reports silence as zero", () => {
    expect(levelFromTimeDomain(samples(128, 128, 128, 128))).toBe(0);
    expect(levelFromTimeDomain(new Uint8Array(0))).toBe(0);
  });

  it("scales a mean distance of 30 to full volume", () => {
    expect(levelFromTimeDomain(samples(158, 158))).toBe(1);
    expect(levelFromTimeDomain(samples(98, 98))).toBe(1);
  });

  it("reports a middle level proportionally", () => {
    expect(levelFromTimeDomain(samples(128, 158))).toBeCloseTo(0.5);
  });

  it("never goes over one, even with extreme samples", () => {
    expect(levelFromTimeDomain(samples(0, 255, 0, 255))).toBe(1);
  });
});
