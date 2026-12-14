import { Channel, convertFileSrc, invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

import type {
  AssemblySummary,
  Backend,
  BookView,
  DocumentInfo,
  EngineChoice,
  ModelProgress,
  ModelStatus,
  RenderSummary,
} from "./types";

const tauriBackend: Backend = {
  listLibrary: () => invoke<BookView[]>("list_library"),
  inspectBook: (path) => invoke<DocumentInfo>("inspect_book", { path }),
  renderChapter: (bookPath, chapter, mode) =>
    invoke<RenderSummary>("render_chapter", { bookPath, chapter, mode }),
  assembleBook: (bookPath) => invoke<AssemblySummary>("assemble_book", { bookPath }),
  loadBook: (bookPath) => invoke<BookView>("load_book", { bookPath }),
  saveResume: (bookPath, chapter, positionMs) =>
    invoke<void>("save_resume", { bookPath, chapter, positionMs }),
  clearResume: (bookPath, chapter) => invoke<void>("clear_resume", { bookPath, chapter }),
  engineSetting: () => invoke<EngineChoice>("engine_setting"),
  setEngine: (engine) => invoke<void>("set_engine_setting", { engine }),
  modelStatus: () => invoke<ModelStatus>("model_status"),
  downloadModels(onProgress) {
    const channel = new Channel<ModelProgress>();
    channel.onmessage = onProgress;
    return invoke<ModelStatus>("download_models", { onProgress: channel });
  },
  cancelModelDownload: () => invoke<void>("cancel_model_download"),
  async pickBook() {
    const selected = await open({
      multiple: false,
      directory: false,
      filters: [{ name: "Libros", extensions: ["epub", "pdf"] }],
    });
    return typeof selected === "string" ? selected : null;
  },
  sourceUrl(file) {
    if (
      file.startsWith("data:") ||
      file.startsWith("http://") ||
      file.startsWith("https://")
    ) {
      return file;
    }
    return convertFileSrc(file);
  },
};

/**
 * Returns the real backend, or the in-memory mock when the dev server is
 * opened with `?mock=1`. The branch is compiled out of production builds.
 */
export async function createBackend(): Promise<Backend> {
  if (import.meta.env.DEV && new URLSearchParams(window.location.search).has("mock")) {
    const { createMockBackend } = await import("./dev-mock");
    return createMockBackend(new URLSearchParams(window.location.search));
  }
  return tauriBackend;
}

/** Turns an IPC rejection into a readable line. */
export function errorMessage(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }
  if (error && typeof error === "object") {
    const candidate = error as { code?: unknown; message?: unknown };
    if (typeof candidate.code === "string" && typeof candidate.message === "string") {
      return `${candidate.code}: ${candidate.message}`;
    }
    if (typeof candidate.message === "string") {
      return candidate.message;
    }
  }
  return "Ha ocurrido un error inesperado.";
}
