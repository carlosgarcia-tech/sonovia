import { errorMessage } from "./api";
import {
  describeChapter,
  describeOutlineChapter,
  playbackLabel,
  type ChapterAction,
  type ChapterActionView,
  type ChapterProgressView,
  type PlaybackState,
} from "./chapter-presentation";
import {
  completionIntro,
  completionWarning,
  isProfileMismatch,
  type CompletionChoice,
} from "./chapter-completion";
import { ENGINE_OPTIONS, engineLabel, voiceSummary } from "./engine";
import { renderLicenseNotices } from "./licenses";
import {
  downloadDetail,
  downloadPercent,
  formatBytes,
  isCancelledDownload,
  isMissingModelsError,
} from "./model-download";
import {
  isAssemblingBook,
  isBusy,
  isRenderingBook,
  isRenderingChapter,
  type Operation,
} from "./operation";
import {
  formatTime,
  progressPercent,
  resumeLabel,
  resumeTarget,
  shouldSave,
  timeSummary,
} from "./player";
import {
  nextTarget,
  previousTarget,
  type NavigationChapter,
  type PreviousTarget,
} from "./playback-nav";
import {
  calculateRenderProgress,
  renderProgressDetail,
  type RenderProgress,
} from "./render-progress";
import type {
  Backend,
  BookView,
  ChapterProfile,
  ChapterView,
  DocumentInfo,
  EngineChoice,
  ModelStatus,
  RenderMode,
  RenderSummary,
} from "./types";

const PROGRESS_POLL_MS = 1_500;

interface Elements {
  importButton: HTMLButtonElement;
  engineSelect: HTMLSelectElement;
  engineNotice: HTMLParagraphElement;
  status: HTMLParagraphElement;
  statusText: HTMLSpanElement;
  statusDetail: HTMLSpanElement;
  statusProgress: HTMLProgressElement;
  libraryList: HTMLUListElement;
  libraryEmpty: HTMLParagraphElement;
  bookPanel: HTMLElement;
  bookTitle: HTMLHeadingElement;
  bookMeta: HTMLElement;
  assembleButton: HTMLButtonElement;
  chapterList: HTMLUListElement;
  outlinePanel: HTMLElement;
  outlineTitle: HTMLHeadingElement;
  outlineMeta: HTMLElement;
  outlineList: HTMLUListElement;
  outlineClose: HTMLButtonElement;
  player: HTMLElement;
  playerState: HTMLElement;
  playerTitle: HTMLElement;
  playerResume: HTMLElement;
  playButton: HTMLButtonElement;
  previousButton: HTMLButtonElement;
  nextButton: HTMLButtonElement;
  seek: HTMLInputElement;
  timeLabel: HTMLSpanElement;
  audio: HTMLAudioElement;
  licensesButton: HTMLButtonElement;
  licensesDialog: HTMLDialogElement;
  licensesContent: HTMLElement;
  downloadDialog: HTMLDialogElement;
  downloadIntro: HTMLParagraphElement;
  downloadDetail: HTMLParagraphElement;
  downloadProgress: HTMLProgressElement;
  downloadError: HTMLParagraphElement;
  downloadCancel: HTMLButtonElement;
  downloadStart: HTMLButtonElement;
  completionDialog: HTMLDialogElement;
  completionIntro: HTMLParagraphElement;
  completionFinishWarning: HTMLParagraphElement;
  completionRestartWarning: HTMLParagraphElement;
  completionCancel: HTMLButtonElement;
  completionRestart: HTMLButtonElement;
  completionFinish: HTMLButtonElement;
}

interface ActiveTrack {
  bookPath: string;
  chapter: ChapterView;
  durationMs: number;
}

export function collectElements(): Elements {
  return {
    importButton: element("import-button", HTMLButtonElement),
    engineSelect: element("engine-select", HTMLSelectElement),
    engineNotice: element("engine-notice", HTMLParagraphElement),
    status: element("status", HTMLParagraphElement),
    statusText: element("status-text", HTMLSpanElement),
    statusDetail: element("status-detail", HTMLSpanElement),
    statusProgress: element("status-progress", HTMLProgressElement),
    libraryList: element("library-list", HTMLUListElement),
    libraryEmpty: element("library-empty", HTMLParagraphElement),
    bookPanel: element("book-panel", HTMLElement),
    bookTitle: element("book-title", HTMLHeadingElement),
    bookMeta: element("book-meta", HTMLElement),
    assembleButton: element("assemble-button", HTMLButtonElement),
    chapterList: element("chapter-list", HTMLUListElement),
    outlinePanel: element("outline-panel", HTMLElement),
    outlineTitle: element("outline-title", HTMLHeadingElement),
    outlineMeta: element("outline-meta", HTMLElement),
    outlineList: element("outline-list", HTMLUListElement),
    outlineClose: element("outline-close", HTMLButtonElement),
    player: element("player", HTMLElement),
    playerState: element("player-state", HTMLElement),
    playerTitle: element("player-title", HTMLElement),
    playerResume: element("player-resume", HTMLElement),
    playButton: element("play-button", HTMLButtonElement),
    previousButton: element("prev", HTMLButtonElement),
    nextButton: element("next", HTMLButtonElement),
    seek: element("seek", HTMLInputElement),
    timeLabel: element("time-label", HTMLSpanElement),
    audio: element("audio", HTMLAudioElement),
    licensesButton: element("licenses-button", HTMLButtonElement),
    licensesDialog: element("licenses-dialog", HTMLDialogElement),
    licensesContent: element("licenses-content", HTMLElement),
    downloadDialog: element("download-dialog", HTMLDialogElement),
    downloadIntro: element("download-intro", HTMLParagraphElement),
    downloadDetail: element("download-detail", HTMLParagraphElement),
    downloadProgress: element("download-progress", HTMLProgressElement),
    downloadError: element("download-error", HTMLParagraphElement),
    downloadCancel: element("download-cancel", HTMLButtonElement),
    downloadStart: element("download-start", HTMLButtonElement),
    completionDialog: element("completion-dialog", HTMLDialogElement),
    completionIntro: element("completion-intro", HTMLParagraphElement),
    completionFinishWarning: element("completion-finish-warning", HTMLParagraphElement),
    completionRestartWarning: element("completion-restart-warning", HTMLParagraphElement),
    completionCancel: element("completion-cancel", HTMLButtonElement),
    completionRestart: element("completion-restart", HTMLButtonElement),
    completionFinish: element("completion-finish", HTMLButtonElement),
  };
}

export class App {
  private readonly backend: Backend;
  private readonly elements: Elements;
  private books: BookView[] = [];
  private selected: BookView | null = null;
  private outline: DocumentInfo | null = null;
  private active: ActiveTrack | null = null;
  private lastSavedMs = 0;
  private operation: Operation = { kind: "idle" };
  private engine: EngineChoice = "edge";
  private playback: PlaybackState = "idle";
  private progressTimer: number | null = null;
  private progressToken = 0;
  private progressBaseline: number | null = null;
  private progressStartedAt: number | null = null;
  private selectToken = 0;
  private saveChain: Promise<void> = Promise.resolve();
  private suppressPauseSave = false;
  private playToken = 0;
  private completionResolve: ((choice: CompletionChoice | null) => void) | null = null;
  private readonly onBookChange: ((path: string) => void) | undefined;

  constructor(
    backend: Backend,
    elements: Elements,
    hooks: { onBookChange?: (path: string) => void } = {},
  ) {
    this.backend = backend;
    this.elements = elements;
    this.onBookChange = hooks.onBookChange;
  }

  async start(): Promise<void> {
    this.bindEvents();
    this.populateEngineOptions();
    renderLicenseNotices(this.elements.licensesContent);
    await this.loadEngine();
    await this.refreshLibrary();
  }

  /** Chapter the player is showing, used by the voice-simulation window. */
  currentChapter(): { index: number; title: string } | null {
    if (this.active) {
      return { index: this.active.chapter.index, title: this.active.chapter.title };
    }
    const book = this.selected;
    const chapter = book?.chapters[0];
    return book && chapter
      ? { index: chapter.index, title: chapter.title }
      : null;
  }

  /** Path of the book currently shown, used to restore its cover. */
  selectedBookPath(): string | null {
    return this.selected?.path ?? this.outline?.path ?? null;
  }

  private bindEvents(): void {
    this.elements.importButton.addEventListener("click", () => void this.importBook());
    this.elements.engineSelect.addEventListener("change", () => void this.selectEngine());
    this.elements.outlineClose.addEventListener("click", () => this.closeOutline());
    this.elements.licensesButton.addEventListener("click", () => {
      this.elements.licensesDialog.showModal();
    });
    this.elements.assembleButton.addEventListener("click", () => void this.assemble());
    this.elements.completionFinish.addEventListener("click", () =>
      this.settleCompletion("finish"),
    );
    this.elements.completionRestart.addEventListener("click", () =>
      this.settleCompletion("restart"),
    );
    this.elements.completionCancel.addEventListener("click", () =>
      this.settleCompletion(null),
    );
    this.elements.completionDialog.addEventListener("cancel", (event) => {
      event.preventDefault();
      this.settleCompletion(null);
    });
    this.elements.playButton.addEventListener("click", () => this.togglePlay());
    this.elements.previousButton.addEventListener("click", () => this.goPrevious());
    this.elements.nextButton.addEventListener("click", () => void this.goNext());
    // Must precede the first `src` so Web Audio can read the asset without
    // tainting the media element.
    this.elements.audio.crossOrigin = "anonymous";
    this.elements.seek.addEventListener("input", () => {
      const audio = this.elements.audio;
      audio.currentTime = Number(this.elements.seek.value) / 1_000;
      this.renderTime();
    });
    this.elements.seek.addEventListener("change", () => this.persistPosition());
    this.elements.audio.addEventListener("timeupdate", () => {
      this.renderTime();
      if (shouldSave(this.lastSavedMs, this.elements.audio.currentTime * 1_000)) {
        this.persistPosition();
      }
    });
    this.elements.audio.addEventListener("pause", () => {
      if (this.suppressPauseSave) {
        this.suppressPauseSave = false;
        return;
      }
      if (this.playback === "ended") {
        return;
      }
      this.setPlayback("paused");
      this.persistPosition();
    });
    this.elements.audio.addEventListener("play", () => this.setPlayback("playing"));
    this.elements.audio.addEventListener("ended", () => this.handleEnded());
    this.elements.audio.addEventListener("error", () => {
      if (!this.active || this.playback === "error") {
        return;
      }
      this.setPlayback("error");
      this.showError("No se pudo cargar el audio del capítulo.");
    });
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "hidden") {
        this.persistPosition();
      }
    });
    window.addEventListener("beforeunload", () => this.persistPosition());
  }

  private populateEngineOptions(): void {
    const select = this.elements.engineSelect;
    select.replaceChildren(
      ...ENGINE_OPTIONS.map((option) => {
        const element = document.createElement("option");
        element.value = option.value;
        element.textContent = option.label;
        return element;
      }),
    );
  }

  /**
   * Reads the engine remembered by the shell and paints the selector.
   *
   * The shell stores it next to the library, so the choice survives a restart
   * and every window sees the same one.
   */
  private async loadEngine(): Promise<void> {
    try {
      this.engine = await this.backend.engineSetting();
    } catch (error) {
      this.showError(errorMessage(error));
    }
    this.elements.engineSelect.value = this.engine;
    this.renderGlobalControls();
  }

  /**
   * Switches the engine for new renders.
   *
   * The selector is locked while the change is in flight, and a failure (a
   * build without the offline feature, missing models, a corrupt setting)
   * restores the previous engine instead of pretending the switch worked.
   * Chapters already rendered keep their audio; an incomplete chapter from the
   * previous engine is reported by the render with `E_RENDER_PROFILE`.
   */
  private async selectEngine(): Promise<void> {
    const requested = this.elements.engineSelect.value as EngineChoice;
    const previous = this.engine;
    if (requested === previous || !this.beginOperation({ kind: "switching" })) {
      this.elements.engineSelect.value = previous;
      return;
    }
    try {
      await this.applyEngine(requested);
    } catch (error) {
      this.elements.engineSelect.value = previous;
      if (requested === "local" && isMissingModelsError(error) && (await this.offerModels())) {
        try {
          await this.applyEngine("local");
        } catch (retryError) {
          this.elements.engineSelect.value = this.engine;
          this.showError(errorMessage(retryError));
        }
      } else if (!isMissingModelsError(error)) {
        this.showError(errorMessage(error));
      }
    } finally {
      this.finishOperation();
    }
  }

  /** Applies an engine the shell has already accepted. */
  private async applyEngine(engine: EngineChoice): Promise<void> {
    await this.backend.setEngine(engine);
    this.engine = engine;
    this.elements.engineSelect.value = engine;
    this.renderGlobalControls();
    this.showStatus(`Voz: ${engineLabel(engine)}.`);
  }

  /**
   * Offers to download the offline voices when the switch failed because they
   * are missing.
   *
   * Resolves `true` only when the voices are installed; the caller then retries
   * the switch. Cancelling or failing leaves the engine untouched and shows
   * the size and the progress in a modal dialog, never in the global status.
   */
  private async offerModels(): Promise<boolean> {
    let status: ModelStatus;
    try {
      status = await this.backend.modelStatus();
    } catch (error) {
      this.showError(errorMessage(error));
      return false;
    }
    if (status.installed) {
      return true;
    }

    const dialog = this.elements.downloadDialog;
    this.elements.downloadIntro.textContent =
      `Son necesarios ${formatBytes(status.required_bytes)}. ` +
      "Se descargan desde GitHub y se verifica su integridad con SHA-256.";
    this.elements.downloadDetail.textContent = "";
    this.elements.downloadError.hidden = true;
    this.elements.downloadProgress.hidden = true;
    this.elements.downloadProgress.value = 0;
    dialog.showModal();

    try {
      let cancelLabel = "Ahora no";
      for (;;) {
        const start = await this.promptDownload(cancelLabel);
        if (!start) {
          return false;
        }
        try {
          await this.runDownload();
          return true;
        } catch (error) {
          if (isCancelledDownload(error)) {
            this.showStatus("Descarga cancelada.");
            return false;
          }
          this.elements.downloadError.textContent = errorMessage(error);
          this.elements.downloadError.hidden = false;
          cancelLabel = "Cerrar";
        }
      }
    } finally {
      this.elements.downloadStart.onclick = null;
      this.elements.downloadCancel.onclick = null;
      dialog.oncancel = null;
      if (dialog.open) {
        dialog.close();
      }
    }
  }

  /** Waits for the dialog buttons. `true` means start (or retry). */
  private promptDownload(cancelLabel: string): Promise<boolean> {
    const start = this.elements.downloadStart;
    const cancel = this.elements.downloadCancel;
    const dialog = this.elements.downloadDialog;
    start.disabled = false;
    start.textContent = cancelLabel === "Cerrar" ? "Reintentar" : "Descargar";
    cancel.disabled = false;
    cancel.textContent = cancelLabel;
    this.elements.downloadProgress.hidden = true;
    return new Promise<boolean>((resolve) => {
      const finish = (value: boolean) => {
        start.onclick = null;
        cancel.onclick = null;
        dialog.oncancel = null;
        resolve(value);
      };
      start.onclick = () => finish(true);
      cancel.onclick = () => finish(false);
      dialog.oncancel = (event) => {
        event.preventDefault();
        finish(false);
      };
    });
  }

  /** Runs the download with live progress and a working cancel button. */
  private async runDownload(): Promise<void> {
    const start = this.elements.downloadStart;
    const cancel = this.elements.downloadCancel;
    const dialog = this.elements.downloadDialog;
    const progress = this.elements.downloadProgress;
    start.disabled = true;
    cancel.disabled = false;
    cancel.textContent = "Cancelar";
    progress.hidden = false;
    progress.value = 0;
    this.elements.downloadError.hidden = true;
    this.elements.downloadDetail.textContent = "Conectando…";

    const cancelDownload = () => {
      cancel.disabled = true;
      this.elements.downloadDetail.textContent = "Cancelando…";
      void this.backend.cancelModelDownload();
    };
    cancel.onclick = cancelDownload;
    dialog.oncancel = (event) => {
      event.preventDefault();
      cancelDownload();
    };

    try {
      const status = await this.backend.downloadModels((model) => {
        progress.value = downloadPercent(model);
        this.elements.downloadDetail.textContent = downloadDetail(model);
      });
      progress.value = 100;
      this.elements.downloadDetail.textContent =
        `${formatBytes(status.total_bytes)} instalados.`;
      this.showStatus("Voces sin conexión instaladas.");
    } finally {
      start.disabled = false;
      cancel.disabled = false;
      cancel.onclick = null;
      dialog.oncancel = null;
    }
  }

  private async refreshLibrary(preferredPath?: string): Promise<void> {
    try {
      this.books = await this.backend.listLibrary();
      this.renderLibrary();
      const target = preferredPath ?? this.selected?.path ?? this.books[0]?.path;
      if (target) {
        await this.selectBook(target);
      } else {
        this.selected = null;
        this.elements.bookPanel.hidden = true;
        this.renderPanels();
      }
    } catch (error) {
      this.showError(errorMessage(error));
      this.renderPanels();
    }
  }

  private async importBook(): Promise<void> {
    if (!this.beginOperation({ kind: "importing" })) {
      return;
    }
    try {
      this.showStatus("Esperando el archivo…");
      const path = await this.backend.pickBook();
      if (!path) {
        this.showStatus("");
        return;
      }
      this.showProgressStatus("Leyendo el libro…", "", null);
      const outline = await this.backend.inspectBook(path);
      this.outline = outline;
      this.renderPanels();
      this.showStatus(`Libro detectado: ${outline.title ?? fileName(path)}.`);
    } catch (error) {
      this.showError(errorMessage(error));
    } finally {
      this.finishOperation();
    }
  }

  private async selectBook(path: string): Promise<void> {
    const token = ++this.selectToken;
    try {
      const book = await this.backend.loadBook(path);
      if (token !== this.selectToken) {
        return;
      }
      // Selecting a library book always dismisses the import outline, so the
      // book panel and the outline panel can never stay visible together.
      this.outline = null;
      this.elements.outlinePanel.hidden = true;
      this.selected = book;
      this.renderLibrary();
      this.renderPanels();
    } catch (error) {
      if (token === this.selectToken) {
        this.showError(errorMessage(error));
        this.renderPanels();
      }
    }
  }

  private async renderChapter(bookPath: string, chapter: number): Promise<void> {
    if (
      !this.beginOperation({
        kind: "rendering",
        bookPath,
        chapterIndex: chapter,
        progress: null,
      })
    ) {
      return;
    }
    this.resetRenderProgress();
    this.showProgressStatus("Preparando fragmentos…", "", null);
    this.startProgressPolling(bookPath, chapter);
    try {
      const summary = await this.renderChapterWithChoice(bookPath, chapter);
      if (!summary) {
        this.showStatus("No se cambió nada: el capítulo sigue como estaba.");
        return;
      }
      this.outline = null;
      this.elements.outlinePanel.hidden = true;
      await this.refreshLibrary(bookPath);
      if (summary.failed > 0) {
        this.showError(
          `El capítulo se guardó con ${summary.failed} fragmento(s) fallido(s). Vuelve a renderizarlo.`,
        );
      } else {
        this.showStatus(
          `Capítulo listo: ${summary.fragments} fragmento(s), ${summary.newly_validated} nuevos.`,
        );
      }
    } catch (error) {
      this.showError(errorMessage(error));
    } finally {
      this.finishOperation();
    }
  }

  /**
   * Renders a chapter, asking what to do when it belongs to another voice.
   *
   * Returns `null` when the user cancelled the dialog; the chapter is left
   * untouched in that case.
   */
  private async renderChapterWithChoice(
    bookPath: string,
    chapter: number,
  ): Promise<RenderSummary | null> {
    try {
      return await this.renderChapterMode(bookPath, chapter, "current");
    } catch (error) {
      if (!isProfileMismatch(error)) {
        throw error;
      }
      const started = this.selected?.chapters.find(
        (item) => item.index === chapter,
      );
      const choice = await this.askCompletion(
        started?.title ?? `Capítulo ${chapter}`,
        started?.profile ?? null,
      );
      if (!choice) {
        return null;
      }
      this.showProgressStatus("Preparando fragmentos…", "", null);
      return this.renderChapterMode(bookPath, chapter, choice);
    }
  }

  /**
   * Renders a chapter, offering the offline voices once when they are missing.
   *
   * The retry uses the same mode: finishing a chapter started offline also
   * needs the models, and the shell must not fall back to Edge.
   */
  private async renderChapterMode(
    bookPath: string,
    chapter: number,
    mode: RenderMode,
  ): Promise<RenderSummary> {
    try {
      return await this.backend.renderChapter(bookPath, chapter, mode);
    } catch (error) {
      if (!isMissingModelsError(error) || !(await this.offerModels())) {
        throw error;
      }
      this.showProgressStatus("Preparando fragmentos…", "", null);
      return this.backend.renderChapter(bookPath, chapter, mode);
    }
  }

  /**
   * Asks how to continue a chapter that belongs to another voice.
   *
   * Resolves `null` when the dialog is dismissed, and nothing is rendered in
   * that case. The warnings come from `chapter-completion.ts`, so the dialog
   * and the documentation describe the same consequences.
   */
  private askCompletion(
    title: string,
    profile: ChapterProfile | null,
  ): Promise<CompletionChoice | null> {
    this.elements.completionIntro.textContent = completionIntro(
      title,
      profile,
      this.engine,
    );
    this.elements.completionFinishWarning.textContent = completionWarning(
      "finish",
      profile,
    );
    this.elements.completionRestartWarning.textContent = completionWarning(
      "restart",
      profile,
    );
    return new Promise((resolve) => {
      this.completionResolve = resolve;
      this.elements.completionDialog.showModal();
      this.elements.completionFinish.focus();
    });
  }

  /** Closes the completion dialog and reports the chosen mode. */
  private settleCompletion(choice: CompletionChoice | null): void {
    const resolve = this.completionResolve;
    if (!resolve) {
      return;
    }
    this.completionResolve = null;
    this.elements.completionDialog.close();
    resolve(choice);
  }

  private async assemble(): Promise<void> {
    const book = this.selected;
    if (!book || !this.beginOperation({ kind: "assembling", bookPath: book.path })) {
      return;
    }
    this.showProgressStatus("Ensamblando…", "", null);
    try {
      const summary = await this.backend.assembleBook(book.path);
      await this.refreshLibrary(book.path);
      const skipped =
        summary.skipped > 0 ? ` ${summary.skipped} capítulo(s) quedaron pendientes.` : "";
      this.showStatus(
        `Audiolibro listo: ${summary.chapters} capítulo(s).${skipped}`,
      );
    } catch (error) {
      this.showError(errorMessage(error));
    } finally {
      this.finishOperation();
    }
  }

  private beginOperation(operation: Operation): boolean {
    if (isBusy(this.operation)) {
      return false;
    }
    // Set the state before the first await so a double click cannot start a
    // second operation, and paint the disabled controls immediately.
    this.operation = operation;
    this.renderPanels();
    return true;
  }

  private finishOperation(): void {
    this.stopProgressPolling();
    this.resetRenderProgress();
    this.operation = { kind: "idle" };
    this.hideProgress();
    this.renderPanels();
    this.renderPlayback();
  }

  private renderPanels(): void {
    if (this.outline) {
      this.renderOutline(this.outline);
    } else if (this.selected) {
      this.renderBook(this.selected);
    } else {
      this.elements.outlinePanel.hidden = true;
      this.elements.bookPanel.hidden = true;
    }
    this.renderGlobalControls();
  }

  private renderGlobalControls(): void {
    const busy = isBusy(this.operation);
    const importing = this.operation.kind === "importing";
    setButton(
      this.elements.importButton,
      importing ? "Preparando…" : "Importar libro",
      importing,
      busy,
    );

    // The engine is fixed while anything is in flight, including the switch
    // itself, so a render never changes voice halfway through.
    const select = this.elements.engineSelect;
    select.disabled = busy;
    select.value = this.engine;
    // Only Edge sends the text to a remote service; offline it stays here.
    this.elements.engineNotice.hidden = this.engine !== "edge";

    const assembling = this.operation.kind === "assembling";
    const disabled =
      busy || !this.selected || this.selected.chapters.length === 0;
    setButton(
      this.elements.assembleButton,
      assembling ? "Ensamblando…" : "Ensamblar audiolibro",
      assembling,
      disabled,
    );
  }

  private renderLibrary(): void {
    const list = this.elements.libraryList;
    list.replaceChildren();
    this.elements.libraryEmpty.hidden = this.books.length > 0;
    for (const book of this.books) {
      const item = document.createElement("li");
      const button = document.createElement("button");
      button.type = "button";
      button.className = "book-item library-item";
      if (book.path === this.selected?.path) {
        button.setAttribute("aria-current", "true");
      }
      const heading = document.createElement("strong");
      heading.className = "library-title";
      heading.textContent = book.title ?? fileName(book.path);
      const meta = document.createElement("small");
      meta.className = "library-meta";
      const ready = book.chapters.filter((chapter) => chapter.track?.available).length;
      meta.textContent = `${book.chapters.length} capítulo(s) · ${ready} listo(s) para escuchar`;
      button.append(heading, meta);
      // The library stays usable while another operation is running.
      button.addEventListener("click", () => void this.selectBook(book.path));
      item.append(button);
      list.append(item);
    }
  }

  private renderBook(book: BookView): void {
    this.elements.outlinePanel.hidden = true;
    this.elements.bookPanel.hidden = false;
    this.elements.bookPanel.setAttribute(
      "aria-busy",
      String(
        isRenderingBook(this.operation, book.path) ||
          isAssemblingBook(this.operation, book.path),
      ),
    );
    this.elements.bookTitle.textContent = book.title ?? fileName(book.path);
    const authors = book.authors.length > 0 ? book.authors.join(", ") : "Autor desconocido";
    const language = book.language ? ` · ${book.language}` : "";
    this.elements.bookMeta.textContent = `${authors}${language}`;
    const coverTitle = document.getElementById("cvT");
    if (coverTitle) {
      coverTitle.textContent = book.title ?? fileName(book.path);
    }
    this.onBookChange?.(book.path);

    const list = this.elements.chapterList;
    list.replaceChildren();
    const active = this.activeReference();
    for (const chapter of book.chapters) {
      const presentation = describeChapter(
        book.path,
        chapter,
        this.operation,
        active,
        this.playback,
      );
      const item = document.createElement("li");
      item.className = "chap chapter";
      const isCurrent =
        active?.bookPath === book.path && active.chapterIndex === chapter.index;
      if (isCurrent) {
        item.setAttribute("aria-current", "true");
      }
      if (presentation.ariaBusy) {
        item.setAttribute("aria-busy", "true");
      }

      const number = document.createElement("span");
      number.className = "n";
      number.textContent = `${chapter.index}.`;

      const info = document.createElement("div");
      info.className = "chapter-info";
      const title = document.createElement("h3");
      title.textContent = chapter.title;
      const details = document.createElement("p");
      details.className = "meta chapter-state";
      details.textContent = presentation.stateText;
      info.append(title, details);
      const voice = voiceSummary(chapter.profile);
      if (voice) {
        const voiceLine = document.createElement("p");
        voiceLine.className = "meta chapter-voice";
        voiceLine.textContent = voice;
        info.append(voiceLine);
      }
      if (presentation.progress) {
        info.append(createProgress(presentation.progress, chapter.index));
      }

      const actions = document.createElement("div");
      actions.className = "chapter-actions";
      for (const action of presentation.actions) {
        actions.append(this.createChapterButton(book, chapter, action));
      }
      if (presentation.hint) {
        const hint = document.createElement("span");
        hint.className = presentation.hint.warning
          ? "chapter-hint warning"
          : "chapter-hint";
        hint.textContent = presentation.hint.text;
        actions.append(hint);
      }

      item.append(number, info, actions);
      list.append(item);
    }
  }

  private createChapterButton(
    book: BookView,
    chapter: ChapterView,
    action: ChapterActionView,
  ): HTMLButtonElement {
    const button = document.createElement("button");
    button.type = "button";
    if (action.primary) {
      button.className = "btn pri";
    } else {
      button.className = "btn";
    }
    setButton(button, action.label, action.busy, action.disabled);
    button.addEventListener("click", () =>
      this.handleChapterAction(book, chapter, action.action),
    );
    return button;
  }

  private handleChapterAction(
    book: BookView,
    chapter: ChapterView,
    action: ChapterAction,
  ): void {
    switch (action) {
      case "render":
      case "retry":
        void this.renderChapter(book.path, chapter.index);
        break;
      case "play":
      case "resume":
        this.playChapter(book, chapter);
        break;
      case "pause":
        this.pausePlayback();
        break;
    }
  }

  private playChapter(book: BookView, chapter: ChapterView): void {
    if (
      this.active?.bookPath === book.path &&
      this.active.chapter.index === chapter.index
    ) {
      this.togglePlay();
      return;
    }
    void this.startPlayback(book, chapter);
  }

  private async startPlayback(book: BookView, chapter: ChapterView): Promise<void> {
    const track = chapter.track;
    if (!track || !track.available) {
      return;
    }
    const audio = this.elements.audio;
    if (this.active) {
      this.persistPosition();
    }
    if (!audio.paused) {
      this.suppressPauseSave = true;
      audio.pause();
    }

    this.active = {
      bookPath: book.path,
      chapter,
      durationMs: track.duration_ms,
    };
    this.elements.player.hidden = false;
    this.elements.playerTitle.textContent = chapter.title;
    this.elements.playerResume.textContent =
      track.resume_ms === null ? "Sin marca guardada" : resumeLabel(track.resume_ms);
    this.elements.seek.max = String(track.duration_ms);
    this.elements.seek.value = "0";
    this.elements.timeLabel.textContent = timeSummary(0, track.duration_ms);
    this.setPlayback("loading");

    const target = resumeTarget(track.resume_ms ?? 0, track.duration_ms);
    this.lastSavedMs = target;
    this.playToken += 1;
    const token = this.playToken;
    audio.src = this.backend.sourceUrl(track.file);
    audio.addEventListener(
      "loadedmetadata",
      () => {
        if (this.playToken !== token) {
          return;
        }
        audio.currentTime = target / 1_000;
        this.renderTime();
      },
      { once: true },
    );
    audio.load();
    try {
      await audio.play();
    } catch (error) {
      if (this.playToken === token) {
        this.setPlayback("error");
        this.showError(`No se pudo reproducir: ${errorMessage(error)}`);
      }
    }
  }

  private navigationChapters(): NavigationChapter[] {
    const active = this.active;
    if (!active) {
      return [];
    }
    const book =
      this.books.find((item) => item.path === active.bookPath) ??
      (this.selected?.path === active.bookPath ? this.selected : null);
    return (
      book?.chapters.map((chapter) => ({
        index: chapter.index,
        hasAudio: Boolean(chapter.track?.available),
      })) ?? []
    );
  }

  private navigationBook(): BookView | null {
    const active = this.active;
    if (!active) {
      return null;
    }
    return (
      this.books.find((item) => item.path === active.bookPath) ??
      (this.selected?.path === active.bookPath ? this.selected : null)
    );
  }

  private goPrevious(): void {
    const active = this.active;
    if (!active) {
      return;
    }
    const target: PreviousTarget | null = previousTarget(
      this.elements.audio.currentTime * 1_000,
      active.chapter.index,
      this.navigationChapters(),
    );
    if (!target) {
      return;
    }
    if (target.kind === "restart") {
      this.elements.audio.currentTime = 0;
      this.renderTime();
      return;
    }
    const book = this.navigationBook();
    const chapter = book?.chapters.find((item) => item.index === target.index);
    if (book && chapter) {
      void this.startPlayback(book, chapter);
    }
  }

  private async goNext(): Promise<void> {
    const active = this.active;
    if (!active) {
      return;
    }
    const target = nextTarget(active.chapter.index, this.navigationChapters());
    if (!target) {
      return;
    }
    const book = this.navigationBook();
    const chapter = book?.chapters.find((item) => item.index === target.index);
    if (book && chapter) {
      await this.startPlayback(book, chapter);
    }
  }

  private updateNavigation(): void {
    const active = this.active;
    if (!active) {
      this.elements.previousButton.disabled = true;
      this.elements.nextButton.disabled = true;
      return;
    }
    const chapters = this.navigationChapters();
    this.elements.previousButton.disabled =
      this.playback === "loading" ||
      previousTarget(
        this.elements.audio.currentTime * 1_000,
        active.chapter.index,
        chapters,
      ) === null;
    this.elements.nextButton.disabled =
      this.playback === "loading" || nextTarget(active.chapter.index, chapters) === null;
  }

  private togglePlay(): void {
    const audio = this.elements.audio;
    if (!this.active || this.playback === "loading") {
      return;
    }
    if (!audio.paused) {
      audio.pause();
      return;
    }
    const token = this.playToken;
    this.setPlayback("loading");
    void audio.play().catch((error: unknown) => {
      if (this.playToken !== token) {
        return;
      }
      this.setPlayback("error");
      this.showError(`No se pudo reproducir: ${errorMessage(error)}`);
    });
  }

  private pausePlayback(): void {
    this.elements.audio.pause();
  }

  private setPlayback(state: PlaybackState): void {
    this.playback = state;
    const playing = state === "playing";
    document.documentElement.toggleAttribute("data-playing", playing);
    document.body.toggleAttribute("data-playing", playing);
    this.renderPlayback();
    this.renderPanels();
  }

  private renderPlayback(): void {
    if (!this.active) {
      this.elements.player.hidden = true;
      this.updateNavigation();
      return;
    }
    this.elements.player.hidden = false;
    this.elements.playerState.textContent = playbackLabel(this.playback);
    switch (this.playback) {
      case "loading":
        this.renderPlayButton("Cargando…", true, true);
        break;
      case "playing":
        this.renderPlayButton("Pausar", false, false);
        break;
      case "paused":
        this.renderPlayButton("Reanudar", false, false);
        break;
      default:
        this.renderPlayButton("Reproducir", false, false);
    }
    this.updateNavigation();
  }

  /**
   * The play button is an icon button, so its label lives in `#play-label`.
   * Replacing the button's children would delete the two SVG icons.
   */
  private renderPlayButton(label: string, busy: boolean, disabled: boolean): void {
    const button = this.elements.playButton;
    button.disabled = disabled;
    button.setAttribute("aria-label", label);
    if (busy) {
      button.setAttribute("aria-busy", "true");
    } else {
      button.removeAttribute("aria-busy");
    }
    const labelElement = button.querySelector<HTMLElement>("#play-label");
    if (labelElement) {
      labelElement.textContent = label;
    }
    let spinner = button.querySelector<HTMLElement>(".spinner");
    if (busy && !spinner) {
      spinner = document.createElement("span");
      spinner.className = "spinner";
      spinner.setAttribute("aria-hidden", "true");
      button.prepend(spinner);
    } else if (!busy && spinner) {
      spinner.remove();
    }
  }

  private persistPosition(): void {
    const active = this.active;
    if (!active) {
      return;
    }
    const positionMs = Math.max(0, Math.floor(this.elements.audio.currentTime * 1_000));
    if (positionMs === this.lastSavedMs) {
      return;
    }
    this.lastSavedMs = positionMs;
    this.enqueueSave(active.bookPath, active.chapter.index, positionMs);
    const resume = this.elements.playerResume;
    if (resume.textContent !== resumeLabel(positionMs)) {
      resume.textContent = `Guardado en ${formatTime(positionMs)}`;
    }
  }

  private clearSavedPosition(): void {
    const active = this.active;
    if (!active) {
      return;
    }
    this.lastSavedMs = 0;
    this.saveChain = this.saveChain
      .then(() => this.backend.clearResume(active.bookPath, active.chapter.index))
      .catch((error: unknown) => this.showError(errorMessage(error)));
  }

  private enqueueSave(bookPath: string, chapter: number, positionMs: number): void {
    this.saveChain = this.saveChain
      .then(() => this.backend.saveResume(bookPath, chapter, positionMs))
      .catch((error: unknown) => this.showError(errorMessage(error)));
  }

  private handleEnded(): void {
    const active = this.active;
    this.clearSavedPosition();
    this.playback = "ended";
    this.elements.audio.currentTime = 0;
    this.elements.playerResume.textContent = "Sin marca guardada";
    this.renderTime();
    if (active) {
      if (active.chapter.track) {
        active.chapter.track.resume_ms = null;
      }
      clearChapterResume(this.books, active.bookPath, active.chapter.index);
      if (this.selected) {
        clearChapterResume(
          [this.selected],
          active.bookPath,
          active.chapter.index,
        );
      }
    }
    this.renderPlayback();
    this.renderPanels();
    this.showStatus("Capítulo terminado. La marca de reanudación se ha borrado.");
  }

  private renderTime(): void {
    const audio = this.elements.audio;
    const durationMs = Number.isFinite(audio.duration) ? audio.duration * 1_000 : 0;
    const positionMs = audio.currentTime * 1_000;
    this.elements.seek.value = String(Math.floor(positionMs));
    this.elements.seek.max = String(Math.floor(durationMs));
    this.elements.seek.style.setProperty(
      "--p",
      `${progressPercent(positionMs, durationMs)}%`,
    );
    this.elements.timeLabel.textContent = timeSummary(positionMs, durationMs);
    this.updateNavigation();
  }

  private renderOutline(outline: DocumentInfo): void {
    this.elements.bookPanel.hidden = true;
    this.elements.outlinePanel.hidden = false;
    this.elements.outlinePanel.setAttribute(
      "aria-busy",
      String(isRenderingBook(this.operation, outline.path)),
    );
    this.elements.outlineTitle.textContent = outline.title ?? fileName(outline.path);
    const authors =
      outline.authors.length > 0 ? outline.authors.join(", ") : "Autor desconocido";
    this.elements.outlineMeta.textContent = `${authors} · ${outline.format.toUpperCase()} · ${outline.chapters.length} capítulo(s)`;
    this.onBookChange?.(outline.path);
    const list = this.elements.outlineList;
    list.replaceChildren();
    for (const chapter of outline.chapters) {
      const presentation = describeOutlineChapter(
        outline.path,
        chapter,
        this.operation,
      );
      const item = document.createElement("li");
      item.className = "chap chapter";
      if (presentation.ariaBusy) {
        item.setAttribute("aria-busy", "true");
      }
      const number = document.createElement("span");
      number.className = "n";
      number.textContent = `${chapter.index}.`;
      const info = document.createElement("div");
      info.className = "chapter-info";
      const title = document.createElement("h3");
      title.textContent = chapter.title;
      const meta = document.createElement("p");
      meta.className = "meta chapter-state";
      meta.textContent = presentation.stateText;
      info.append(title, meta);
      if (presentation.progress) {
        info.append(createProgress(presentation.progress, chapter.index));
      }

      const actions = document.createElement("div");
      actions.className = "chapter-actions";
      const render = document.createElement("button");
      render.type = "button";
      render.className = "btn";
      setButton(
        render,
        presentation.action.label,
        presentation.action.busy,
        presentation.action.disabled,
      );
      render.addEventListener("click", () =>
        void this.renderChapter(outline.path, chapter.index),
      );
      actions.append(render);

      item.append(number, info, actions);
      list.append(item);
    }
  }

  private closeOutline(): void {
    this.outline = null;
    this.elements.outlinePanel.hidden = true;
    this.renderPanels();
  }

  private startProgressPolling(bookPath: string, chapter: number): void {
    this.stopProgressPolling();
    const token = ++this.progressToken;
    this.progressTimer = window.setInterval(() => {
      void this.pollRenderProgress(bookPath, chapter, token);
    }, PROGRESS_POLL_MS);
    void this.pollRenderProgress(bookPath, chapter, token);
  }

  private stopProgressPolling(): void {
    this.progressToken += 1;
    if (this.progressTimer !== null) {
      window.clearInterval(this.progressTimer);
      this.progressTimer = null;
    }
  }

  private async pollRenderProgress(
    bookPath: string,
    chapter: number,
    token: number,
  ): Promise<void> {
    try {
      const book = await this.backend.loadBook(bookPath);
      if (
        token !== this.progressToken ||
        !isRenderingChapter(this.operation, bookPath, chapter)
      ) {
        return;
      }
      const current = book.chapters.find((item) => item.index === chapter);
      if (!current) {
        return;
      }
      let progress: RenderProgress | null = null;
      if (current.fragments_total > 0) {
        if (this.progressBaseline === null || this.progressStartedAt === null) {
          this.progressBaseline = current.fragments_validated;
          this.progressStartedAt = Date.now();
        }
        progress = calculateRenderProgress({
          total: current.fragments_total,
          validated: current.fragments_validated,
          baselineValidated: this.progressBaseline,
          elapsedMs: Date.now() - this.progressStartedAt,
        });
      }
      if (this.operation.kind === "rendering") {
        this.operation = { ...this.operation, progress };
      }
      this.renderPanels();
      if (!this.elements.status.classList.contains("error")) {
        if (progress) {
          this.showProgressStatus(
            "Sintetizando el capítulo…",
            renderProgressDetail(progress),
            progress.percent,
          );
        } else {
          this.showProgressStatus("Preparando fragmentos…", "", null);
        }
      }
    } catch {
      // A progress read is best-effort. The render itself reports failures and
      // the next poll may succeed; never replace the operation status here.
    }
  }

  private resetRenderProgress(): void {
    this.progressBaseline = null;
    this.progressStartedAt = null;
  }

  private showStatus(message: string): void {
    setText(this.elements.statusText, message);
    setText(this.elements.statusDetail, "");
    this.elements.status.className = "status";
    this.hideProgress();
  }

  private showProgressStatus(
    message: string,
    detail: string,
    percent: number | null,
  ): void {
    setText(this.elements.statusText, message);
    setText(this.elements.statusDetail, detail);
    this.elements.status.className = "status";
    const progress = this.elements.statusProgress;
    progress.hidden = false;
    progress.max = 100;
    if (percent === null) {
      progress.removeAttribute("value");
      progress.removeAttribute("aria-valuetext");
    } else {
      progress.value = Math.max(0, Math.min(100, percent));
      progress.setAttribute("aria-valuetext", `${Math.round(percent)} %`);
    }
  }

  private hideProgress(): void {
    const progress = this.elements.statusProgress;
    progress.hidden = true;
    progress.removeAttribute("value");
    progress.removeAttribute("aria-valuetext");
    setText(this.elements.statusDetail, "");
  }

  private showError(message: string): void {
    setText(this.elements.statusText, message);
    setText(this.elements.statusDetail, "");
    this.elements.status.className = "status error";
    this.hideProgress();
  }

  private activeReference(): { bookPath: string; chapterIndex: number } | null {
    return this.active
      ? {
          bookPath: this.active.bookPath,
          chapterIndex: this.active.chapter.index,
        }
      : null;
  }
}

function createProgress(
  view: ChapterProgressView,
  chapterIndex: number,
): HTMLProgressElement {
  const progress = document.createElement("progress");
  progress.className = "chapter-progress";
  progress.max = view.max;
  progress.setAttribute("aria-label", `Progreso del capítulo ${chapterIndex}`);
  progress.setAttribute("aria-valuetext", view.label);
  if (view.value === null) {
    progress.removeAttribute("value");
  } else {
    progress.value = view.value;
  }
  return progress;
}

function setButton(
  button: HTMLButtonElement,
  label: string,
  busy: boolean,
  disabled: boolean,
): void {
  button.disabled = disabled;
  if (busy) {
    const spinner = document.createElement("span");
    spinner.className = "spinner";
    spinner.setAttribute("aria-hidden", "true");
    button.replaceChildren(spinner, document.createTextNode(label));
    button.setAttribute("aria-busy", "true");
  } else {
    button.replaceChildren(document.createTextNode(label));
    button.removeAttribute("aria-busy");
  }
}

function clearChapterResume(
  books: BookView[],
  bookPath: string,
  chapterIndex: number,
): void {
  for (const book of books) {
    if (book.path !== bookPath) {
      continue;
    }
    const chapter = book.chapters.find((item) => item.index === chapterIndex);
    if (chapter?.track) {
      chapter.track.resume_ms = null;
    }
  }
}

function setText(element: HTMLElement, text: string): void {
  if (element.textContent !== text) {
    element.textContent = text;
  }
}

function fileName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] ?? path;
}

function element<T extends HTMLElement>(
  id: string,
  constructor: { new (): T },
): T {
  const found = document.getElementById(id);
  if (!(found instanceof constructor)) {
    throw new Error(`Falta el elemento #${id} en la interfaz`);
  }
  return found;
}
