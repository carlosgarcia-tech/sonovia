import { describe, expect, it } from "vitest";

import { nextTarget, previousTarget } from "../src/playback-nav";

const chapters = [
  { index: 1, hasAudio: true },
  { index: 2, hasAudio: false },
  { index: 3, hasAudio: true },
  { index: 4, hasAudio: true },
];

describe("previousTarget", () => {
  it("restarts after the first five seconds", () => {
    expect(previousTarget(5_001, 3, chapters)).toEqual({ kind: "restart" });
  });

  it("keeps restarting even on the first chapter", () => {
    expect(previousTarget(9_000, 1, chapters)).toEqual({ kind: "restart" });
  });

  it("moves to the previous chapter with audio inside five seconds", () => {
    expect(previousTarget(2_000, 3, chapters)).toEqual({ kind: "chapter", index: 1 });
  });

  it("is disabled on the first chapter inside the window", () => {
    expect(previousTarget(2_000, 1, chapters)).toBeNull();
  });

  it("is disabled when no previous chapter has audio", () => {
    expect(
      previousTarget(0, 2, [
        { index: 1, hasAudio: false },
        { index: 2, hasAudio: true },
      ]),
    ).toBeNull();
  });
});

describe("nextTarget", () => {
  it("skips chapters without audio", () => {
    expect(nextTarget(1, chapters)).toEqual({ index: 3, hasAudio: true });
  });

  it("moves to the next chapter when it is ready", () => {
    expect(nextTarget(3, chapters)).toEqual({ index: 4, hasAudio: true });
  });

  it("is disabled on the last chapter", () => {
    expect(nextTarget(4, chapters)).toBeNull();
  });

  it("is disabled when the current chapter is unknown", () => {
    expect(nextTarget(99, chapters)).toBeNull();
  });
});
