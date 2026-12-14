/**
 * Converts time-domain audio samples into the 0..1 level used by the wave.
 *
 * `AnalyserNode.getByteTimeDomainData` centres silence at 128, so the mean
 * distance from the centre is the loudness. The divisor matches the mockup: a
 * mean of 30 already counts as full volume.
 */
export function levelFromTimeDomain(samples: Uint8Array): number {
  if (samples.length === 0) {
    return 0;
  }
  let sum = 0;
  for (const sample of samples) {
    sum += Math.abs(sample - 128);
  }
  return Math.min(1, sum / samples.length / 30);
}
