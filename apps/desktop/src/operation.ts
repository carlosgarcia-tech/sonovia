// Single description of the long-running operation the UI is performing.
//
// Every control derives its disabled state and its label from this value, so a
// new button cannot forget to lock itself while a render is in progress.

import type { RenderProgress } from "./render-progress";

export type Operation =
  | { kind: "idle" }
  | { kind: "importing" }
  | { kind: "switching" }
  | {
      kind: "rendering";
      bookPath: string;
      chapterIndex: number;
      progress: RenderProgress | null;
    }
  | { kind: "assembling"; bookPath: string };

export const IDLE: Operation = { kind: "idle" };

export function isBusy(operation: Operation): boolean {
  return operation.kind !== "idle";
}

export function canStartOperation(operation: Operation): boolean {
  return operation.kind === "idle";
}

export function isRenderingChapter(
  operation: Operation,
  bookPath: string,
  chapterIndex: number,
): boolean {
  return (
    operation.kind === "rendering" &&
    operation.bookPath === bookPath &&
    operation.chapterIndex === chapterIndex
  );
}

export function isRenderingBook(operation: Operation, bookPath: string): boolean {
  return operation.kind === "rendering" && operation.bookPath === bookPath;
}

export function isAssemblingBook(operation: Operation, bookPath: string): boolean {
  return operation.kind === "assembling" && operation.bookPath === bookPath;
}
