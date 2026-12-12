import { describe, expect, it } from "vitest";

import {
  calculateRenderProgress,
  formatApproxDuration,
  renderProgressDetail,
} from "../src/render-progress";

describe("calculateRenderProgress", () => {
  it("stays indeterminate until the total is known", () => {
    const progress = calculateRenderProgress({
      total: 0,
      validated: 0,
      baselineValidated: 0,
      elapsedMs: 0,
    });
    expect(progress.total).toBe(0);
    expect(progress.percent).toBe(0);
    expect(progress.remainingMs).toBeNull();
    expect(renderProgressDetail(progress)).toBe("");
  });

  it("reports the real percentage", () => {
    const progress = calculateRenderProgress({
      total: 12,
      validated: 7,
      baselineValidated: 5,
      elapsedMs: 4_000,
    });
    expect(progress.percent).toBe(58);
    expect(progress.pending).toBe(5);
    expect(progress.newValidated).toBe(2);
    expect(progress.remainingMs).toBeNull();
    expect(renderProgressDetail(progress)).toContain("Calculando…");
  });

  it("estimates the remaining time after three new fragments", () => {
    const progress = calculateRenderProgress({
      total: 12,
      validated: 8,
      baselineValidated: 5,
      elapsedMs: 9_000,
    });
    // 9 s / 3 new fragments = 3 s each; 4 pending -> 12 s.
    expect(progress.newValidated).toBe(3);
    expect(progress.remainingMs).toBe(12_000);
    expect(renderProgressDetail(progress)).toBe(
      "8 de 12 fragmentos · 66 % · faltan aprox. 12 s",
    );
  });

  it("does not count already validated fragments as new", () => {
    const progress = calculateRenderProgress({
      total: 10,
      validated: 9,
      baselineValidated: 9,
      elapsedMs: 30_000,
    });
    expect(progress.newValidated).toBe(0);
    expect(progress.remainingMs).toBeNull();
  });

  it("marks completion without a remaining estimate", () => {
    const progress = calculateRenderProgress({
      total: 5,
      validated: 5,
      baselineValidated: 0,
      elapsedMs: 10_000,
    });
    expect(progress.percent).toBe(100);
    expect(progress.pending).toBe(0);
    expect(progress.remainingMs).toBe(0);
    expect(renderProgressDetail(progress)).toBe(
      "5 de 5 fragmentos · 100 % · completo",
    );
  });

  it("clamps inconsistent counters", () => {
    const progress = calculateRenderProgress({
      total: 3,
      validated: 99,
      baselineValidated: 99,
      elapsedMs: 1_000,
    });
    expect(progress.validated).toBe(3);
    expect(progress.percent).toBe(100);
  });

  it("ignores invalid input", () => {
    const progress = calculateRenderProgress({
      total: Number.NaN,
      validated: -5,
      baselineValidated: -1,
      elapsedMs: Number.NaN,
    });
    expect(progress.total).toBe(0);
    expect(progress.validated).toBe(0);
    expect(progress.remainingMs).toBeNull();
  });
});

describe("formatApproxDuration", () => {
  it("uses seconds, minutes and hours", () => {
    expect(formatApproxDuration(0)).toBe("0 s");
    expect(formatApproxDuration(5_000)).toBe("5 s");
    expect(formatApproxDuration(60_000)).toBe("1 min");
    expect(formatApproxDuration(3_600_000)).toBe("1 h");
    expect(formatApproxDuration(3_660_000)).toBe("1 h 1 min");
  });

  it("never shows invalid values", () => {
    expect(formatApproxDuration(-1)).toBe("0 s");
    expect(formatApproxDuration(Number.NaN)).toBe("0 s");
  });
});
