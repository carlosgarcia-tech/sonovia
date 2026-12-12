import { describe, expect, it } from "vitest";

import {
  SAVE_INTERVAL_MS,
  formatTime,
  progressPercent,
  resumeLabel,
  resumeTarget,
  shouldSave,
  timeSummary,
} from "../src/player";

describe("resumeTarget", () => {
  it("starts at zero without a mark", () => {
    expect(resumeTarget(0, 10_000)).toBe(0);
    expect(resumeTarget(-50, 10_000)).toBe(0);
  });

  it("keeps a mark inside the track", () => {
    expect(resumeTarget(4_500, 10_000)).toBe(4_500);
  });

  it("clamps a mark at or past the end", () => {
    expect(resumeTarget(10_000, 10_000)).toBe(9_000);
    expect(resumeTarget(25_000, 10_000)).toBe(9_000);
  });

  it("keeps the mark when the duration is unknown", () => {
    expect(resumeTarget(4_500, 0)).toBe(4_500);
    expect(resumeTarget(4_500, Number.NaN)).toBe(4_500);
  });

  it("survives a shorter track than one second", () => {
    expect(resumeTarget(500, 400)).toBe(0);
  });
});

describe("formatTime", () => {
  it("formats minutes and seconds", () => {
    expect(formatTime(0)).toBe("0:00");
    expect(formatTime(5_000)).toBe("0:05");
    expect(formatTime(65_000)).toBe("1:05");
  });

  it("adds hours when needed", () => {
    expect(formatTime(3_661_000)).toBe("1:01:01");
  });

  it("rejects invalid input without throwing", () => {
    expect(formatTime(-1)).toBe("0:00");
    expect(formatTime(Number.NaN)).toBe("0:00");
  });
});

describe("shouldSave", () => {
  it("waits for the interval", () => {
    expect(shouldSave(1_000, 1_000 + SAVE_INTERVAL_MS - 1)).toBe(false);
    expect(shouldSave(1_000, 1_000 + SAVE_INTERVAL_MS)).toBe(true);
  });

  it("ignores rewinds", () => {
    expect(shouldSave(8_000, 2_000)).toBe(false);
  });
});

describe("progressPercent", () => {
  it("stays between zero and one hundred", () => {
    expect(progressPercent(5_000, 10_000)).toBe(50);
    expect(progressPercent(20_000, 10_000)).toBe(100);
    expect(progressPercent(-1, 10_000)).toBe(0);
    expect(progressPercent(1, 0)).toBe(0);
  });
});

describe("labels", () => {
  it("describes the resume mark", () => {
    expect(resumeLabel(65_000)).toBe("Reanudar en 1:05");
  });

  it("shows current, total and remaining time", () => {
    expect(timeSummary(5_000, 65_000)).toBe("0:05 / 1:05 · quedan 1:00");
  });

  it("never shows negative remaining time", () => {
    expect(timeSummary(70_000, 65_000)).toBe("1:10 / 1:05 · quedan 0:00");
    expect(timeSummary(Number.NaN, Number.NaN)).toBe("0:00 / 0:00 · quedan 0:00");
  });
});
