// Mirrors the JSON produced by the Rust shell. Keep this file in sync with
// `crates/application/src/player.rs` and `apps/desktop/src-tauri/src/commands.rs`.

export type ChapterState = "empty" | "partial" | "ready";

/** Engine that synthesizes the audio. */
export type EngineChoice = "edge" | "local";

/** How a render treats a chapter started with another voice. */
export type RenderMode = "current" | "finish" | "restart";

/** Step of the offline model download. */
export type ModelPhase =
  | "downloading"
  | "verifying"
  | "extracting"
  | "installing"
  | "completed";

/** Progress of one offline voice download. */
export interface ModelProgress {
  voice: string;
  phase: ModelPhase;
  downloaded: number;
  total: number;
  overall_downloaded: number;
  overall_total: number;
}

/** Installation state of the offline voices. */
export interface ModelStatus {
  installed: boolean;
  missing: string[];
  required_bytes: number;
  total_bytes: number;
}

/** Engine and voices recorded for one chapter. */
export interface ChapterProfile {
  engine: EngineChoice;
  voice_es: string | null;
  voice_en: string | null;
}

export interface ChapterTrack {
  index: number;
  title: string;
  file: string;
  duration_ms: number;
  bytes: number;
  resume_ms: number | null;
  available: boolean;
}

export interface ChapterView {
  index: number;
  id: string;
  title: string;
  level: number;
  fragments_total: number;
  fragments_validated: number;
  state: ChapterState;
  profile: ChapterProfile | null;
  track: ChapterTrack | null;
}

export interface BookView {
  path: string;
  title: string | null;
  authors: string[];
  language: string | null;
  chapters: ChapterView[];
}

export interface ChapterOption {
  index: number;
  title: string;
  level: number;
}

export interface DocumentInfo {
  path: string;
  title: string | null;
  authors: string[];
  format: string;
  chapters: ChapterOption[];
}

export interface RenderSummary {
  fragments: number;
  already_validated: number;
  newly_validated: number;
  failed: number;
}

export interface AssemblySummary {
  chapters: number;
  skipped: number;
  output_dir: string;
}

export interface Backend {
  listLibrary(): Promise<BookView[]>;
  inspectBook(path: string): Promise<DocumentInfo>;
  renderChapter(bookPath: string, chapter: number, mode?: RenderMode): Promise<RenderSummary>;
  assembleBook(bookPath: string): Promise<AssemblySummary>;
  loadBook(bookPath: string): Promise<BookView>;
  saveResume(bookPath: string, chapter: number, positionMs: number): Promise<void>;
  clearResume(bookPath: string, chapter: number): Promise<void>;
  engineSetting(): Promise<EngineChoice>;
  setEngine(engine: EngineChoice): Promise<void>;
  modelStatus(): Promise<ModelStatus>;
  downloadModels(onProgress: (progress: ModelProgress) => void): Promise<ModelStatus>;
  cancelModelDownload(): Promise<void>;
  pickBook(): Promise<string | null>;
  sourceUrl(file: string): string;
}
