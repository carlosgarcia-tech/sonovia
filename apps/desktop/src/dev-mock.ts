// Development-only backend used by the Playwright suite.
//
// It mimics the IPC contract without touching the filesystem, so the UI flows
// can be tested on machines where the Tauri shell cannot run. Production
// builds never load this module.

import type {
  AssemblySummary,
  Backend,
  BookView,
  ChapterState,
  DocumentInfo,
  RenderSummary,
} from "./types";

const SAMPLE_PATH = "/libros/relato.epub";
const SAMPLE_TITLE = "Relato de prueba";
const SAMPLE_AUTHOR = "Ana Ejemplo";
const TRACK_DURATION_MS = 12_000;
const CHAPTER_TITLES = ["El comienzo", "El regreso"];

export function createMockBackend(params: URLSearchParams): Backend {
  const fail = params.get("fail");
  const rendered = new Set<number>();
  const assembled = new Set<number>();
  const positions = new Map<number, number>();
  const audio = sampleAudio();

  function chapterState(index: number): ChapterState {
    return rendered.has(index) ? "ready" : "empty";
  }

  function view(): BookView {
    return {
      path: SAMPLE_PATH,
      title: SAMPLE_TITLE,
      authors: [SAMPLE_AUTHOR],
      language: "es",
      chapters: CHAPTER_TITLES.map((title, offset) => {
        const index = offset + 1;
        const state = chapterState(index);
        return {
          index,
          id: `mock:${index}`,
          title,
          level: 1,
          fragments_total: rendered.has(index) ? 2 : 0,
          fragments_validated: rendered.has(index) ? 2 : 0,
          state,
          track: assembled.has(index)
            ? {
                index,
                title,
                file: audio,
                duration_ms: TRACK_DURATION_MS,
                bytes: audio.length,
                resume_ms: positions.get(index) ?? null,
                available: true,
              }
            : null,
        };
      }),
    };
  }

  return {
    async listLibrary() {
      return rendered.size > 0 ? [view()] : [];
    },

    async inspectBook(path) {
      if (fail === "inspect") {
        throw { code: "E_DOC_PARSE", message: `No se pudo leer ${path}` };
      }
      const info: DocumentInfo = {
        path,
        title: SAMPLE_TITLE,
        authors: [SAMPLE_AUTHOR],
        format: "epub",
        chapters: CHAPTER_TITLES.map((title, offset) => ({
          index: offset + 1,
          title,
          level: 1,
        })),
      };
      return info;
    },

    async renderChapter(_bookPath, chapter) {
      if (fail === "render") {
        throw { code: "E_TTS_NETWORK", message: "El servicio de voz no responde" };
      }
      rendered.add(chapter);
      const summary: RenderSummary = {
        fragments: 2,
        already_validated: 0,
        newly_validated: 2,
        failed: 0,
      };
      return summary;
    },

    async assembleBook(_bookPath) {
      for (const index of rendered) {
        assembled.add(index);
      }
      const summary: AssemblySummary = {
        chapters: assembled.size,
        skipped: 0,
        output_dir: "/tmp/sonovia/audio/relato",
      };
      return summary;
    },

    async loadBook() {
      return view();
    },

    async saveResume(_bookPath, chapter, positionMs) {
      positions.set(chapter, Math.max(0, Math.floor(positionMs)));
    },

    async clearResume(_bookPath, chapter) {
      positions.delete(chapter);
    },

    async pickBook() {
      return SAMPLE_PATH;
    },

    sourceUrl(file) {
      return file;
    },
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
