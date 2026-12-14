/**
 * Stable book-cover tint.
 *
 * The hue must not change between sessions or between machines for the same
 * book, so it is derived from the path with a small deterministic hash instead
 * of the book index.
 */
export function bookHue(path: string): number {
  let hash = 0;
  for (let index = 0; index < path.length; index += 1) {
    hash = (hash * 31 + path.charCodeAt(index)) % 360;
  }
  return hash;
}
