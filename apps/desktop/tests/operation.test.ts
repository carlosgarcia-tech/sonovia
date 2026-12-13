import { describe, expect, it } from "vitest";

import {
  canStartOperation,
  isAssemblingBook,
  isBusy,
  isRenderingBook,
  isRenderingChapter,
} from "../src/operation";

const idle = { kind: "idle" } as const;
const importing = { kind: "importing" } as const;
const switching = { kind: "switching" } as const;
const rendering = {
  kind: "rendering",
  bookPath: "/libros/a.epub",
  chapterIndex: 2,
  progress: null,
} as const;
const assembling = {
  kind: "assembling",
  bookPath: "/libros/a.epub",
} as const;

describe("operation", () => {
  it("only idle is free", () => {
    expect(isBusy(idle)).toBe(false);
    expect(canStartOperation(idle)).toBe(true);
    expect(isBusy(importing)).toBe(true);
    expect(isBusy(switching)).toBe(true);
    expect(isBusy(rendering)).toBe(true);
    expect(isBusy(assembling)).toBe(true);
    expect(canStartOperation(rendering)).toBe(false);
  });

  it("matches the chapter that is rendering", () => {
    expect(isRenderingChapter(rendering, "/libros/a.epub", 2)).toBe(true);
    expect(isRenderingChapter(rendering, "/libros/a.epub", 1)).toBe(false);
    expect(isRenderingChapter(rendering, "/libros/b.epub", 2)).toBe(false);
    expect(isRenderingChapter(idle, "/libros/a.epub", 2)).toBe(false);
    expect(isRenderingChapter(assembling, "/libros/a.epub", 2)).toBe(false);
  });

  it("matches the book that owns the operation", () => {
    expect(isRenderingBook(rendering, "/libros/a.epub")).toBe(true);
    expect(isRenderingBook(rendering, "/libros/b.epub")).toBe(false);
    expect(isAssemblingBook(assembling, "/libros/a.epub")).toBe(true);
    expect(isAssemblingBook(assembling, "/libros/b.epub")).toBe(false);
    expect(isRenderingBook(assembling, "/libros/a.epub")).toBe(false);
  });
});
