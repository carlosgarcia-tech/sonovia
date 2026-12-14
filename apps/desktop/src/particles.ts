/**
 * Particle canvas copied from `mockup.html`.
 *
 * The drawing code is intentionally imperative and canvas-only, so it is kept
 * out of the appearance store. `createParticles` only starts a frame loop when
 * the chosen effect is not `none` and the user did not ask for reduced motion.
 */
import type { ParticleMode } from "./themes";

interface Particle {
  x: number;
  y: number;
  r: number;
  v: number;
  s: number;
  k: number;
}

type HueProvider = () => number;

export interface Particles {
  set(mode: ParticleMode | "none"): void;
}

export function createParticles(canvas: HTMLCanvasElement, hue: HueProvider): Particles {
  const maybeContext = canvas.getContext("2d");
  if (!maybeContext) {
    return { set() {} };
  }
  let mode: ParticleMode | "none" = "none";
  let particles: Particle[] = [];
  let frame = 0;
  let width = 0;
  let height = 0;

  const resize = (): void => {
    width = canvas.width = window.innerWidth;
    height = canvas.height = window.innerHeight;
  };
  window.addEventListener("resize", resize);
  resize();

  const context = maybeContext;
  const make = (): Particle => ({
    x: Math.random() * width,
    y: Math.random() * height,
    r: Math.random() * 2 + 1,
    v: Math.random() * 0.6 + 0.3,
    s: Math.random() * 6.28,
    k: Math.random(),
  });

  function tick(time: number): void {
    context.clearRect(0, 0, width, height);
    const accent = hue();
    for (const particle of particles) {
      const p = particle;
      if (mode === "petal") {
        p.y += p.v * 1.1;
        p.x += Math.sin(time / 1200 + p.s) * 0.7 + 0.3;
        p.s += 0.01;
        context.fillStyle = `oklch(.85 .08 ${accent} / .75)`;
        context.beginPath();
        context.ellipse(p.x, p.y, p.r * 3.2, p.r * 1.6, p.s, 0, 6.28);
        context.fill();
      } else if (mode === "star") {
        context.fillStyle = `oklch(.95 .03 ${accent} / ${0.25 + 0.6 * Math.abs(Math.sin(time / 1500 + p.s))})`;
        context.fillRect(p.x, p.y, p.r, p.r);
        p.y += p.v * 0.05;
      } else if (mode === "rain") {
        p.y += p.v * 14;
        context.strokeStyle = `oklch(.8 .15 ${accent + (p.k > 0.5 ? 160 : 0)} / .35)`;
        context.beginPath();
        context.moveTo(p.x, p.y);
        context.lineTo(p.x - 2, p.y - p.r * 14);
        context.stroke();
      } else if (mode === "ki") {
        p.y -= p.v * 2.4;
        p.x += Math.sin(time / 700 + p.s) * 0.9;
        const alpha = 0.25 + 0.6 * Math.abs(Math.sin(time / 500 + p.s));
        context.fillStyle = `oklch(.9 .17 ${accent} / ${alpha})`;
        context.shadowColor = `oklch(.85 .2 ${accent})`;
        context.shadowBlur = 16;
        context.beginPath();
        context.ellipse(p.x, p.y, p.r * 0.9, p.r * 3, 0, 0, 6.28);
        context.fill();
        context.shadowBlur = 0;
      } else if (mode === "fly") {
        p.x += Math.sin(time / 2000 + p.s) * 0.5;
        p.y -= p.v * 0.3;
        const alpha = 0.3 + 0.6 * Math.abs(Math.sin(time / 900 + p.s));
        context.fillStyle = `oklch(.9 .17 ${accent} / ${alpha})`;
        context.shadowColor = `oklch(.9 .17 ${accent})`;
        context.shadowBlur = 12;
        context.beginPath();
        context.arc(p.x, p.y, p.r, 0, 6.28);
        context.fill();
        context.shadowBlur = 0;
      } else if (mode === "feather") {
        p.y += p.v * 0.85;
        p.x += Math.sin(time / 1400 + p.s) * 1.1;
        p.s += 0.012;
        context.save();
        context.translate(p.x, p.y);
        context.rotate(Math.sin(p.s) * 0.7);
        context.fillStyle = "rgba(40,40,46,.55)";
        context.beginPath();
        context.ellipse(0, 0, p.r * 4.2, p.r * 1.3, 0, 0, 6.28);
        context.fill();
        context.restore();
      } else if (mode === "spark") {
        p.y -= p.v * 0.45;
        p.x += Math.sin(time / 1100 + p.s) * 0.6;
        const alpha = 0.3 + 0.7 * Math.abs(Math.sin(time / 650 + p.s));
        context.fillStyle = `rgba(255,213,128,${alpha})`;
        context.shadowColor = "#ffd580";
        context.shadowBlur = 14;
        context.beginPath();
        context.arc(p.x, p.y, p.r * 1.1, 0, 6.28);
        context.fill();
        context.shadowBlur = 0;
      } else if (mode === "goldstar") {
        p.y += p.v * 0.2;
        const alpha = 0.25 + 0.65 * Math.abs(Math.sin(time / 900 + p.s));
        context.fillStyle = `rgba(237,187,0,${alpha})`;
        context.shadowColor = "#edbb00";
        context.shadowBlur = 10;
        context.beginPath();
        context.arc(p.x, p.y, p.r * 1.15, 0, 6.28);
        context.fill();
        context.shadowBlur = 0;
      }
      if (p.y > height + 20) p.y = -20;
      if (p.y < -20) p.y = height + 20;
      if (p.x > width + 20) p.x = -20;
    }
    frame = window.requestAnimationFrame(tick);
  }

  return {
    set(next) {
      mode = next;
      window.cancelAnimationFrame(frame);
      frame = 0;
      context.clearRect(0, 0, width, height);
      if (mode === "none" || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
        return;
      }
      const count =
        mode === "rain" ? 70 : mode === "ki" ? 60 : mode === "star" ? 110 : 45;
      particles = Array.from({ length: count }, make);
      frame = window.requestAnimationFrame(tick);
    },
  };
}
