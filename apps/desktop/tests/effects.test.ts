import { describe, expect, it } from "vitest";

import { playerTilt, stageTilt } from "../src/effects";

describe("stageTilt", () => {
  it("keeps the resting angle at the centre of the stage", () => {
    expect(stageTilt(0.5, 0.5)).toEqual({ x: -8, y: -28 });
  });

  it("tilts opposite ways on each side", () => {
    const left = stageTilt(0, 0.5);
    const right = stageTilt(1, 0.5);
    const top = stageTilt(0.5, 0);
    const bottom = stageTilt(0.5, 1);
    expect(left.y).toBe(-63);
    expect(right.y).toBe(7);
    expect(top.x).toBe(12);
    expect(bottom.x).toBe(-28);
  });
});

describe("playerTilt", () => {
  it("stays flat at the centre", () => {
    const centre = playerTilt(0.5, 0.5);
    expect(centre.x).toBeCloseTo(0);
    expect(centre.y).toBeCloseTo(0);
  });

  it("moves within the 7 degree range of the mockup", () => {
    const corners = [playerTilt(0, 0), playerTilt(1, 0), playerTilt(0, 1), playerTilt(1, 1)];
    for (const corner of corners) {
      expect(Math.abs(corner.x)).toBeLessThanOrEqual(3.5);
      expect(Math.abs(corner.y)).toBeLessThanOrEqual(3.5);
    }
    expect(playerTilt(1, 0.5).y).toBeCloseTo(3.5);
    expect(playerTilt(0.5, 1).x).toBeCloseTo(-3.5);
  });
});
