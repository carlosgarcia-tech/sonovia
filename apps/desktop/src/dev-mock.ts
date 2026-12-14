// Development-only backend used by the Playwright suite.
//
// It mimics the IPC contract without touching the filesystem, so the UI flows
// can be tested on machines where the Tauri shell cannot run. Production
// builds never load this module.
//
// Query parameters understood by the mock:
// - `fail=inspect|render|assemble` makes that command fail.
// - `cancel=1` makes the file picker return null.
// - `delay=MS` waits between fragments, so progress can be observed.
// - `fragments=N` sets the fragment count per chapter (default 2).
// - `partial=1` leaves one fragment failed.
// - `seeded=1` starts with every book already rendered and assembled.
// - `books=2` exposes a second sample book.
// - `engine=edge|local` starts with that voice and remembers it, like the
//   real shell does in its store.
// - `fail=engine` makes the voice switch fail.
// - `models=missing` starts without the offline voices, so choosing them opens
//   the download dialog.
// - `fail=download` makes the model download fail once.
// - `profile=edge|local` starts chapter 1 from that engine and leaves one
//   fragment pending, so rendering it with another voice asks how to finish.

import type {
  AssemblySummary,
  Backend,
  BookView,
  ChapterProfile,
  ChapterState,
  DocumentInfo,
  EngineChoice,
  ModelProgress,
  ModelStatus,
  RenderSummary,
} from "./types";

interface MockBook {
  path: string;
  title: string;
  author: string;
  chapters: string[];
}

const BOOKS = [
  {
    path: "/libros/relato.epub",
    title: "Relato de prueba",
    author: "Ana Ejemplo",
    chapters: ["El comienzo", "El regreso"],
  },
  {
    path: "/libros/otro.epub",
    title: "Otro relato",
    author: "Luis Ejemplo",
    chapters: ["Otra introducción"],
  },
] as const satisfies readonly MockBook[];

const TRACK_DURATION_MS = 12_000;
const ENGINE_KEY = "sonovia.mock.engine";

const MODEL_BYTES = {
  es: 67_207_890,
  en: 82_038_311,
};
const MODEL_TOTAL_BYTES = MODEL_BYTES.es + MODEL_BYTES.en;
const MODEL_VOICES = [
  { voice: "es_MX-claude-high", bytes: MODEL_BYTES.es },
  { voice: "en_US-libritts_r-medium", bytes: MODEL_BYTES.en },
];

export function createMockBackend(params: URLSearchParams): Backend {
  const fail = params.get("fail");
  const cancel = params.get("cancel") === "1";
  const delayMs = Math.max(0, numberParam(params, "delay", 0));
  const chapterFragments = Math.max(1, Math.floor(numberParam(params, "fragments", 2)));
  const partial = params.get("partial") === "1";
  const seeded = params.get("seeded") === "1";
  const books: MockBook[] =
    params.get("books") === "2" ? [...BOOKS] : [BOOKS[0]];
  const audio = sampleAudio();
  let engine = initialEngine(params);
  let modelsInstalled = params.get("models") !== "missing";
  let downloading = false;
  let downloadCancelled = false;

  const totals = new Map<string, number>();
  const validated = new Map<string, number>();
  const assembled = new Set<string>();
  const positions = new Map<string, number>();
  const rendering = new Set<string>();
  const profiles = new Map<string, ChapterProfile>();

  if (seeded) {
    for (const book of books) {
      const key = chapterKey(book.path, 1);
      totals.set(key, chapterFragments);
      validated.set(key, chapterFragments);
      assembled.add(key);
      profiles.set(key, profileFor(engine));
    }
  }

  const seededProfile = params.get("profile");
  const [firstBook] = books;
  if (firstBook && (seededProfile === "edge" || seededProfile === "local")) {
    const key = chapterKey(firstBook.path, 1);
    totals.set(key, chapterFragments);
    validated.set(key, Math.max(0, chapterFragments - 1));
    profiles.set(key, profileFor(seededProfile));
  }

  function chapterState(bookPath: string, index: number): ChapterState {
    const total = totals.get(chapterKey(bookPath, index)) ?? 0;
    const done = Math.min(total, validated.get(chapterKey(bookPath, index)) ?? 0);
    if (total === 0) {
      return "empty";
    }
    return done === total ? "ready" : "partial";
  }

  function bookHasData(book: MockBook): boolean {
    return book.chapters.some((_, offset) => {
      const key = chapterKey(book.path, offset + 1);
      return (totals.get(key) ?? 0) > 0;
    });
  }

  function view(book: MockBook): BookView {
    return {
      path: book.path,
      title: book.title,
      authors: [book.author],
      language: "es",
      chapters: book.chapters.map((title, offset) => {
        const index = offset + 1;
        const key = chapterKey(book.path, index);
        const total = totals.get(key) ?? 0;
        const done = Math.min(total, validated.get(key) ?? 0);
        return {
          index,
          id: `mock:${book.path}:${index}`,
          title,
          level: 1,
          fragments_total: total,
          fragments_validated: done,
          state: chapterState(book.path, index),
          profile: profiles.get(key) ?? null,
          track: assembled.has(key)
            ? {
                index,
                title,
                file: audio,
                duration_ms: TRACK_DURATION_MS,
                bytes: audio.length,
                resume_ms: positions.get(key) ?? null,
                available: true,
              }
            : null,
        };
      }),
    };
  }

  function findBook(bookPath: string): MockBook {
    const found = books.find((book) => book.path === bookPath);
    if (!found) {
      throw { code: "E_PLAYER_NO_BOOK", message: `Libro desconocido: ${bookPath}` };
    }
    return found;
  }

  return {
    async listLibrary() {
      return books.filter(bookHasData).map(view);
    },

    async inspectBook(path) {
      if (fail === "inspect") {
        throw { code: "E_DOC_PARSE", message: `No se pudo leer ${path}` };
      }
      const book = books.find((item) => item.path === path) ?? books[0] ?? BOOKS[0];
      const info: DocumentInfo = {
        path,
        title: book.title,
        authors: [book.author],
        format: "epub",
        chapters: book.chapters.map((title, offset) => ({
          index: offset + 1,
          title,
          level: 1,
        })),
      };
      return info;
    },

    async renderChapter(bookPath, chapter, mode = "current") {
      if (fail === "render") {
        throw { code: "E_TTS_NETWORK", message: "El servicio de voz no responde" };
      }
      if (rendering.size > 0) {
        throw { code: "E_TEST_DUPLICATE", message: "Ya hay un render en curso" };
      }
      const key = chapterKey(bookPath, chapter);
      const stored = profiles.get(key) ?? null;
      if (mode === "current" && stored && stored.engine !== engine) {
        throw {
          code: "E_RENDER_PROFILE",
          message: `El capítulo pertenece a ${stored.engine}`,
        };
      }
      const targetEngine = mode === "finish" ? (stored?.engine ?? engine) : engine;
      if (targetEngine === "local" && !modelsInstalled) {
        throw { code: "E_LOCAL_MODEL", message: "Faltan los modelos sin conexión" };
      }
      if (mode === "restart") {
        totals.delete(key);
        validated.delete(key);
        profiles.delete(key);
        positions.delete(key);
      }
      rendering.add(key);
      try {
        const existingTotal = totals.get(key) ?? 0;
        const existingDone = Math.min(existingTotal, validated.get(key) ?? 0);
        const total = Math.max(existingTotal, chapterFragments);
        totals.set(key, total);
        validated.set(key, existingDone);
        const target = partial ? Math.max(existingDone, total - 1) : total;
        for (let done = existingDone + 1; done <= target; done += 1) {
          await sleep(delayMs);
          validated.set(key, done);
        }
        profiles.set(key, stored && mode === "finish" ? stored : profileFor(engine));
        const failed = total - target;
        const summary: RenderSummary = {
          fragments: total,
          already_validated: existingDone,
          newly_validated: target - existingDone,
          failed,
        };
        return summary;
      } finally {
        rendering.delete(key);
      }
    },

    async assembleBook(bookPath) {
      if (fail === "assemble") {
        throw { code: "E_ASSEMBLY_IO", message: "No se pudo escribir el MP3" };
      }
      const book = findBook(bookPath);
      let chapters = 0;
      let skipped = 0;
      for (let index = 1; index <= book.chapters.length; index += 1) {
        const key = chapterKey(bookPath, index);
        const total = totals.get(key) ?? 0;
        const done = Math.min(total, validated.get(key) ?? 0);
        if (total > 0 && done === total) {
          assembled.add(key);
          chapters += 1;
        } else {
          skipped += 1;
        }
      }
      const summary: AssemblySummary = {
        chapters,
        skipped,
        output_dir: "/tmp/sonovia/audio/relato",
      };
      return summary;
    },

    async loadBook(bookPath) {
      const book = findBook(bookPath);
      if (!bookHasData(book)) {
        throw { code: "E_PLAYER_NO_BOOK", message: `Libro sin renderizar: ${bookPath}` };
      }
      return view(book);
    },

    async saveResume(bookPath, chapter, positionMs) {
      positions.set(chapterKey(bookPath, chapter), Math.max(0, Math.floor(positionMs)));
    },

    async clearResume(bookPath, chapter) {
      positions.delete(chapterKey(bookPath, chapter));
    },

    async engineSetting() {
      return engine;
    },

    async setEngine(requested) {
      if (fail === "engine") {
        throw { code: "E_CONFIG", message: "Este build no incluye el motor sin conexión" };
      }
      if (requested === "local" && !modelsInstalled) {
        throw { code: "E_LOCAL_MODEL", message: "Faltan los modelos sin conexión" };
      }
      engine = requested;
      storeEngine(engine);
    },

    async modelStatus(): Promise<ModelStatus> {
      return {
        installed: modelsInstalled,
        missing: modelsInstalled
          ? []
          : MODEL_VOICES.map((model) => model.voice),
        required_bytes: modelsInstalled ? 0 : MODEL_TOTAL_BYTES,
        total_bytes: MODEL_TOTAL_BYTES,
      };
    },

    async downloadModels(onProgress) {
      if (downloading) {
        throw { code: "E_MODEL_BUSY", message: "Ya hay una descarga en curso" };
      }
      if (fail === "download") {
        throw { code: "E_MODEL_NETWORK", message: "No se pudo descargar el modelo" };
      }
      downloading = true;
      downloadCancelled = false;
      try {
        let done = 0;
        for (const model of MODEL_VOICES) {
          let downloaded = 0;
          while (downloaded < model.bytes) {
            await sleep(delayMs || 30);
            guardCancelled(downloadCancelled);
            downloaded = Math.min(
              model.bytes,
              downloaded + Math.ceil(model.bytes / 8),
            );
            onProgress(
              progress(model.voice, "downloading", downloaded, model.bytes, done),
            );
          }
          for (const phase of ["verifying", "extracting", "installing"] as const) {
            await sleep(delayMs || 30);
            guardCancelled(downloadCancelled);
            onProgress(progress(model.voice, phase, model.bytes, model.bytes, done));
          }
          done += model.bytes;
          onProgress(
            progress(model.voice, "completed", model.bytes, model.bytes, done),
          );
        }
        modelsInstalled = true;
        return await this.modelStatus();
      } finally {
        downloading = false;
      }
    },

    async cancelModelDownload() {
      downloadCancelled = true;
    },

    async pickBook() {
      if (cancel) {
        return null;
      }
      return books[0]?.path ?? BOOKS[0].path;
    },

    sourceUrl(file) {
      return file;
    },
  };
}

function chapterKey(bookPath: string, chapter: number): string {
  return `${bookPath}#${chapter}`;
}

const EDGE_PROFILE: ChapterProfile = {
  engine: "edge",
  voice_es: "es-MX-DaliaNeural",
  voice_en: "en-US-AvaMultilingualNeural",
};

const LOCAL_PROFILE: ChapterProfile = {
  engine: "local",
  voice_es: "es_MX-claude-high",
  voice_en: "en_US-libritts_r-medium",
};

function profileFor(engine: EngineChoice): ChapterProfile {
  return engine === "local" ? LOCAL_PROFILE : EDGE_PROFILE;
}

function initialEngine(params: URLSearchParams): EngineChoice {
  const requested = params.get("engine");
  const engine =
    requested === "local"
      ? "local"
      : requested === "edge"
        ? "edge"
        : storedEngine();
  storeEngine(engine);
  return engine;
}

function storedEngine(): EngineChoice {
  try {
    return localStorage.getItem(ENGINE_KEY) === "local" ? "local" : "edge";
  } catch {
    return "edge";
  }
}

function storeEngine(engine: EngineChoice): void {
  try {
    localStorage.setItem(ENGINE_KEY, engine);
  } catch {
    // A browser with storage disabled keeps the choice for this session only.
  }
}

function numberParam(
  params: URLSearchParams,
  name: string,
  fallback: number,
): number {
  const raw = params.get(name);
  if (raw === null) {
    return fallback;
  }
  const value = Number(raw);
  return Number.isFinite(value) ? value : fallback;
}

function sleep(ms: number): Promise<void> {
  if (ms <= 0) {
    return Promise.resolve();
  }
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

function guardCancelled(cancelled: boolean): void {
  if (cancelled) {
    throw { code: "E_MODEL_CANCELLED", message: "Descarga cancelada" };
  }
}

function progress(
  voice: string,
  phase: ModelProgress["phase"],
  downloaded: number,
  total: number,
  done: number,
): ModelProgress {
  return {
    voice,
    phase,
    downloaded,
    total,
    overall_downloaded: Math.min(MODEL_TOTAL_BYTES, done + downloaded),
    overall_total: MODEL_TOTAL_BYTES,
  };
}

// 8 kHz, mono, 8-bit PCM silence. Small enough for a data URL and long enough
// to exercise resume and progress.
function sampleAudio(): string {
  const sampleRate = 8_000;
  const samples = (sampleRate * TRACK_DURATION_MS) / 1_000;
  const bytes = new Uint8Array(44 + samples);
  const view = new DataView(bytes.buffer);
  const writeAscii = (offset: number, text: string) => {
    for (let index = 0; index < text.length; index += 1) {
      bytes[offset + index] = text.charCodeAt(index);
    }
  };

  writeAscii(0, "RIFF");
  view.setUint32(4, 36 + samples, true);
  writeAscii(8, "WAVE");
  writeAscii(12, "fmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, sampleRate, true);
  view.setUint16(32, 1, true);
  view.setUint16(34, 8, true);
  writeAscii(36, "data");
  view.setUint32(40, samples, true);
  bytes.fill(128, 44);

  let binary = "";
  const chunk = 0x8000;
  for (let offset = 0; offset < bytes.length; offset += chunk) {
    binary += String.fromCharCode(...bytes.subarray(offset, offset + chunk));
  }
  return `data:audio/wav;base64,${btoa(binary)}`;
}
