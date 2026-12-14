/**
 * Illustrative synthesis model copied from `mockup.html`.
 *
 * It never produces audio: it only turns a Spanish phrase into a phoneme
 * timeline and sampled curves so the "Cómo se genera la voz" window can draw
 * them. Everything is pure, which makes it testable without a browser.
 */
export type PhoneKind =
  | "vowel"
  | "nasal"
  | "liquid"
  | "fric"
  | "stop"
  | "affric"
  | "pause";

export interface Phoneme {
  p: string;
  stressed: boolean;
}

export interface Segment {
  p: string;
  word: number;
  kind: PhoneKind;
  dur: number;
  start: number;
  stressed?: boolean;
}

export interface VoiceTimeline {
  segs: Segment[];
  words: string[];
  total: number;
  question: boolean;
}

const UNITS = [
  "cero", "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve",
  "diez", "once", "doce", "trece", "catorce", "quince", "dieciséis", "diecisiete",
  "dieciocho", "diecinueve", "veinte", "veintiuno", "veintidós", "veintitrés",
  "veinticuatro", "veinticinco", "veintiséis", "veintisiete", "veintiocho",
  "veintinueve",
];
const TENS = ["", "", "", "treinta", "cuarenta", "cincuenta", "sesenta", "setenta", "ochenta", "noventa"];
const HUNDREDS = [
  "", "ciento", "doscientos", "trescientos", "cuatrocientos", "quinientos",
  "seiscientos", "setecientos", "ochocientos", "novecientos",
];

function join(head: string, rest: number, separator = " "): string {
  return rest ? head + separator + numberWords(rest) : head;
}

export function numberWords(value: number): string {
  const n = value;
  if (n < 30) return UNITS[n] ?? "";
  if (n < 100) return join(TENS[Math.floor(n / 10)] ?? "", n % 10, " y ");
  if (n === 100) return "cien";
  if (n < 1_000) return join(HUNDREDS[Math.floor(n / 100)] ?? "", n % 100);
  const thousands = Math.floor(n / 1_000);
  const head =
    thousands === 1
      ? "mil"
      : numberWords(thousands).replace(/veintiuno$/, "veintiún").replace(/uno$/, "un") + " mil";
  return join(head, n % 1_000);
}

const spell = (digits: string): string =>
  digits.length > 6 ? [...digits].map((digit) => UNITS[Number(digit)]).join(" ") : numberWords(Number(digits));

export function normalize(text: string): string {
  return String(text)
    .toLowerCase()
    .replace(/\d+/g, (digits) => ` ${spell(digits)} `)
    .replace(/[^a-záéíóúüñ.,;:!? ]/g, " ")
    .replace(/\s+([.,;:!?])/g, "$1")
    .replace(/\s+/g, " ")
    .trim();
}

const VOWEL: Record<string, string> = {
  a: "a", e: "e", i: "i", o: "o", u: "u",
  "á": "a", "é": "e", "í": "i", "ó": "o", "ú": "u", "ü": "w",
};
const PLAIN: Record<string, string> = {
  b: "b", v: "b", d: "d", f: "f", j: "x", k: "k", m: "m", n: "n",
  "ñ": "ɲ", p: "p", s: "s", t: "t", z: "s", l: "l", w: "w",
};
const front = (character: string | undefined): boolean =>
  Boolean(character) && "eiéí".includes(character as string);

type Rule = (word: string, index: number) => [string[], number];

const at = (word: string, index: number): string => word[index] ?? "";

const RULES: Partial<Record<string, Rule>> = {
  c: (word, index) =>
    at(word, index + 1) === "h"
      ? [["tʃ"], 2]
      : [[front(at(word, index + 1)) ? "s" : "k"], 1],
  g: (word, index) =>
    at(word, index + 1) === "u" && front(at(word, index + 2))
      ? [["g"], 2]
      : [[front(at(word, index + 1)) ? "x" : "g"], 1],
  q: (word, index) => [["k"], at(word, index + 1) === "u" ? 2 : 1],
  l: (word, index) => (at(word, index + 1) === "l" ? [["ʝ"], 2] : [["l"], 1]),
  r: (word, index) =>
    at(word, index + 1) === "r"
      ? [["r"], 2]
      : [[index === 0 || "lns".includes(at(word, index - 1)) ? "r" : "ɾ"], 1],
  y: (word, index) => [[VOWEL[at(word, index + 1)] ? "ʝ" : "i"], 1],
  x: () => [["k", "s"], 1],
  h: () => [[], 1],
};

function rule(word: string, index: number): [string[], number] {
  const character = word[index] ?? "";
  const handler = RULES[character];
  return handler
    ? handler(word, index)
    : [[VOWEL[character] ?? PLAIN[character] ?? character], 1];
}

function stressIndex(word: string): number {
  const marked = word.search(/[áéíóú]/);
  if (marked >= 0) return marked;
  const nuclei = [...word.matchAll(/[aeo]+|[iu]+(?![aeo])|[iu](?=[aeo])/g)]
    .map((match) => {
      const strong = word.slice(match.index).match(/^[iu]?([aeo])/);
      return strong
        ? match.index + strong[0].length - 1
        : match.index + match[0].length - 1;
    })
    .filter((value, index, all) => value !== all[index - 1]);
  const fromEnd = /[aeiouns]$/.test(word) ? 2 : 1;
  return nuclei[Math.max(0, nuclei.length - fromEnd)] ?? -1;
}

export function phonemes(word: string): Phoneme[] {
  const result: Phoneme[] = [];
  const stress = stressIndex(word);
  for (let index = 0; index < word.length; ) {
    const [list, used] = rule(word, index);
    for (const phone of list) {
      result.push({ p: phone, stressed: index === stress });
    }
    index += used;
  }
  return result;
}

const KINDS: Record<string, string> = {
  vowel: "aeiou",
  nasal: "mnɲ",
  liquid: "lɾrwʝ",
  fric: "fsx",
  stop: "bdgptk",
};

function kindOf(phone: string): PhoneKind {
  if (phone === "tʃ") return "affric";
  const found = Object.keys(KINDS).find((kind) => (KINDS[kind] ?? "").includes(phone));
  return (found as PhoneKind | undefined) ?? "liquid";
}

const DURATION: Record<PhoneKind, number> = {
  vowel: 0.085,
  nasal: 0.065,
  liquid: 0.055,
  fric: 0.095,
  stop: 0.07,
  affric: 0.11,
  pause: 0,
};
const PAUSE: Record<string, number> = {
  ".": 0.32, "!": 0.32, "?": 0.32, ",": 0.18, ";": 0.22, ":": 0.22,
};

export function timeline(text: string, rate = 1): VoiceTimeline {
  const words = normalize(text).split(" ").filter(Boolean);
  const segs: Segment[] = [];
  let at = 0;
  const push = (segment: Omit<Segment, "start" | "dur"> & { dur: number }): void => {
    segs.push({ ...segment, start: at, dur: segment.dur / rate });
    at += segment.dur / rate;
  };
  words.forEach((raw, word) => {
    const clean = raw.replace(/[^a-záéíóúüñ]/g, "");
    const mark = raw.slice(-1);
    for (const phone of phonemes(clean)) {
      const kind = kindOf(phone.p);
      push({
        p: phone.p,
        stressed: phone.stressed,
        word,
        kind,
        dur: DURATION[kind] * (phone.stressed ? 1.35 : 1),
      });
    }
    if (PAUSE[mark] && word < words.length - 1) {
      push({ p: "‖", word, kind: "pause", dur: PAUSE[mark] });
    }
  });
  return { segs, words, total: at, question: /\?\s*$/.test(text) };
}

export function segAt(line: VoiceTimeline, time: number): Segment | undefined {
  return line.segs.find((segment) => time < segment.start + segment.dur) ?? line.segs[line.segs.length - 1];
}

export function voiced(segment: Segment | undefined): boolean {
  return Boolean(
    segment &&
      (["vowel", "nasal", "liquid"].includes(segment.kind) || "bdg".includes(segment.p)),
  );
}

const FORMANTS: Record<string, [number, number, number]> = {
  a: [800, 1300, 2500], e: [500, 1900, 2600], i: [300, 2300, 3000],
  o: [500, 900, 2500], u: [320, 750, 2300],
  m: [250, 1100, 2200], n: [250, 1500, 2400], "ɲ": [270, 2000, 2800],
  l: [380, 1300, 2700], "ɾ": [420, 1500, 2400], r: [420, 1400, 2300],
  w: [320, 800, 2300], "ʝ": [300, 2100, 2900], b: [250, 900, 2100],
  d: [250, 1600, 2500], g: [250, 1900, 2300],
};
const NOISE: Record<string, [number, number]> = {
  s: [6200, 1500], f: [4500, 2800], x: [2200, 900], "tʃ": [3600, 1100],
  t: [4200, 1800], k: [2300, 900], p: [1200, 900], b: [900, 700],
  d: [3000, 1200], g: [1900, 800],
};
const bell = (frequency: number, center: number, width: number): number =>
  Math.exp(-(((frequency - center) / width) ** 2));
const LOUD: Partial<Record<PhoneKind, number>> = { vowel: 1, liquid: 0.7, nasal: 0.55 };

const DEFAULT_FORMANT: [number, number, number] = [800, 1300, 2500];

function voicedEnergy(phone: string, frequency: number): number {
  return (FORMANTS[phone] ?? DEFAULT_FORMANT).reduce(
    (sum, center, index) => sum + bell(frequency, center, 110 + index * 70) * (1 - index * 0.22),
    0,
  );
}

export function pitchAt(line: VoiceTimeline, time: number, base: number): number {
  const segment = segAt(line, time);
  if (!voiced(segment)) return 0;
  const ratio = time / line.total;
  const tail = Math.max(0, (ratio - 0.8) / 0.2);
  const accent = segment?.stressed
    ? Math.sin((Math.PI * (time - segment.start)) / segment.dur) * 0.14
    : 0;
  return base * (1.14 - 0.28 * ratio + accent + (line.question ? tail * 0.5 : -tail * 0.08));
}

export function energy(segment: Segment, progress: number, frequency: number): number {
  if (segment.kind === "pause") return 0;
  const pair = NOISE[segment.p];
  const noise = pair ? bell(frequency, pair[0], pair[1]) : 0;
  if (segment.kind === "stop" || segment.kind === "affric") {
    if (progress < 0.55) {
      return voiced(segment) ? bell(frequency, 200, 180) * 0.5 : 0;
    }
    return noise * 0.85;
  }
  if (segment.kind === "fric") return noise * 0.8;
  return Math.min(
    1,
    voicedEnergy(segment.p, frequency) *
      (LOUD[segment.kind] ?? 0) *
      Math.sin(Math.PI * (0.12 + 0.76 * progress)),
  );
}

const hash = (value: number): number => {
  const raw = Math.sin(value * 12.9898) * 43758.5453;
  return (raw - Math.floor(raw)) * 2 - 1;
};
const AMPLITUDE: Partial<Record<PhoneKind, number>> = { vowel: 0.9, liquid: 0.55, nasal: 0.4 };

export function sample(line: VoiceTimeline, time: number, base: number): number {
  const segment = segAt(line, time);
  if (!segment || segment.kind === "pause") return 0;
  const progress = (time - segment.start) / segment.dur;
  const envelope = Math.min(1, progress * 5, (1 - progress) * 5) * 0.75 + 0.25;
  const noise = hash(Math.floor(time * 48_000));
  if (segment.kind === "fric") return noise * 0.35 * envelope;
  if (segment.kind === "stop" || segment.kind === "affric") {
    return progress < 0.55 ? 0 : noise * (1 - progress) * 1.4;
  }
  const fundamental = pitchAt(line, time, base);
  const phase = (time * fundamental) % 1;
  const firstFormant = (FORMANTS[segment.p] ?? DEFAULT_FORMANT)[0] ?? 800;
  const pulse =
    Math.exp(-phase * 4) * Math.sin((2 * Math.PI * firstFormant * phase) / fundamental) +
    0.25 * Math.sin(2 * Math.PI * phase);
  return Math.max(
    -1,
    Math.min(
      1,
      (pulse + noise * 0.04) * (AMPLITUDE[segment.kind] ?? 0) * envelope,
    ),
  );
}
