import { errorMessage } from "./api";
import {
  chapterStateLabel,
  formatTime,
  progressPercent,
  resumeLabel,
  resumeTarget,
  shouldSave,
} from "./player";
import type { Backend, BookView, ChapterView, DocumentInfo } from "./types";

interface Elements {
  importButton: HTMLButtonElement;
  status: HTMLParagraphElement;
  libraryList: HTMLUListElement;
  libraryEmpty: HTMLParagraphElement;
  bookPanel: HTMLElement;
  bookTitle: HTMLHeadingElement;
  bookMeta: HTMLParagraphElement;
  assembleButton: HTMLButtonElement;
  chapterList: HTMLUListElement;
  outlinePanel: HTMLElement;
  outlineTitle: HTMLHeadingElement;
  outlineMeta: HTMLParagraphElement;
  outlineList: HTMLUListElement;
  outlineClose: HTMLButtonElement;
  player: HTMLElement;
  playerTitle: HTMLHeadingElement;
  playerResume: HTMLParagraphElement;
  playButton: HTMLButtonElement;
  seek: HTMLInputElement;
  timeLabel: HTMLSpanElement;
  audio: HTMLAudioElement;
}

interface ActiveTrack {
  bookPath: string;
  chapter: ChapterView;
  durationMs: number;
}

export function collectElements(): Elements {
  return {
    importButton: element("import-button", HTMLButtonElement),
    status: element("status", HTMLParagraphElement),
    libraryList: element("library-list", HTMLUListElement),
    libraryEmpty: element("library-empty", HTMLParagraphElement),
    bookPanel: element("book-panel", HTMLElement),
    bookTitle: element("book-title", HTMLHeadingElement),
    bookMeta: element("book-meta", HTMLParagraphElement),
    assembleButton: element("assemble-button", HTMLButtonElement),
    chapterList: element("chapter-list", HTMLUListElement),
    outlinePanel: element("outline-panel", HTMLElement),
    outlineTitle: element("outline-title", HTMLHeadingElement),
    outlineMeta: element("outline-meta", HTMLParagraphElement),
    outlineList: element("outline-list", HTMLUListElement),
    outlineClose: element("outline-close", HTMLButtonElement),
    player: element("player", HTMLElement),
    playerTitle: element("player-title", HTMLHeadingElement),
    playerResume: element("player-resume", HTMLParagraphElement),
    playButton: element("play-button", HTMLButtonElement),
    seek: element("seek", HTMLInputElement),
    timeLabel: element("time-label", HTMLSpanElement),
    audio: element("audio", HTMLAudioElement),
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
  private busy = false;
  private saveChain: Promise<void> = Promise.resolve();
  private suppressPauseSave = false;
  private playToken = 0;

  constructor(backend: Backend, elements: Elements) {
    this.backend = backend;
    this.elements = elements;
  }

  async start(): Promise<void> {
    this.bindEvents();
    await this.refreshLibrary();
  }

  private bindEvents(): void {
    this.elements.importButton.addEventListener("click", () => void this.importBook());
    this.elements.outlineClose.addEventListener("click", () => this.closeOutline());
    this.elements.assembleButton.addEventListener("click", () => void this.assemble());
    this.elements.playButton.addEventListener("click", () => void this.togglePlay());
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
      this.elements.playButton.textContent = "Reproducir";
      if (this.suppressPauseSave) {
        this.suppressPauseSave = false;
        return;
      }
      this.persistPosition();
    });
    this.elements.audio.addEventListener("play", () => {
      this.elements.playButton.textContent = "Pausar";
    });
    this.elements.audio.addEventListener("ended", () => this.handleEnded());
    this.elements.audio.addEventListener("error", () => {
      if (this.active) {
        this.showError("No se pudo cargar el audio del capítulo.");
      }
    });
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "hidden") {
        this.persistPosition();
      }
    });
    window.addEventListener("beforeunload", () => this.persistPosition());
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
      }
    } catch (error) {
      this.showError(errorMessage(error));
    }
  }

  private async importBook(): Promise<void> {
    if (this.busy) {
      return;
    }
    this.setBusy(true, "Esperando el archivo…");
    try {
      const path = await this.backend.pickBook();
      if (!path) {
        this.setBusy(false);
        return;
      }
      this.setBusy(true, "Leyendo el libro…");
      const outline = await this.backend.inspectBook(path);
      this.outline = outline;
      this.renderOutline(outline);
      this.setBusy(false, `Libro detectado: ${outline.title ?? fileName(path)}.`);
    } catch (error) {
      this.setBusy(false);
      this.showError(errorMessage(error));
    }
  }

  private async selectBook(path: string): Promise<void> {
    try {
      const book = await this.backend.loadBook(path);
      this.selected = book;
      this.renderLibrary();
      this.renderBook(book);
    } catch (error) {
      this.showError(errorMessage(error));
    }
  }

  private async renderChapter(chapter: number): Promise<void> {
    const book = this.outline ?? this.selected;
    if (!book || this.busy) {
      return;
    }
    const path = book.path;
    this.setBusy(true, "Sintetizando el capítulo… puede tardar unos minutos.");
    try {
      const summary = await this.backend.renderChapter(path, chapter);
      this.closeOutline();
      await this.refreshLibrary(path);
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
      this.setBusy(false);
    }
  }

  private async assemble(): Promise<void> {
    const book = this.selected;
    if (!book || this.busy) {
      return;
    }
    this.setBusy(true, "Ensamblando el audiolibro con FFmpeg…");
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
      this.setBusy(false);
    }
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
    this.active = null;
    this.elements.playButton.textContent = "Reproducir";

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
    this.elements.timeLabel.textContent = `0:00 / ${formatTime(track.duration_ms)}`;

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
    void audio.play().catch((error: unknown) => {
      this.showError(`No se pudo reproducir: ${errorMessage(error)}`);
    });
  }

  private async togglePlay(): Promise<void> {
    const audio = this.elements.audio;
    if (!this.active) {
      return;
    }
    if (audio.paused) {
      try {
        await audio.play();
      } catch (error) {
        this.showError(`No se pudo reproducir: ${errorMessage(error)}`);
      }
    } else {
      audio.pause();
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
    this.elements.playButton.textContent = "Reproducir";
    this.elements.audio.currentTime = 0;
    this.elements.playerResume.textContent = "Terminado";
    this.renderTime();
    if (active && this.selected?.path === active.bookPath && active.chapter.track) {
      active.chapter.track.resume_ms = null;
      this.renderBook(this.selected);
    }
    this.showStatus("Capítulo terminado. La marca de reanudación se ha borrado.");
  }

  private renderTime(): void {
    const audio = this.elements.audio;
    const durationMs = Number.isFinite(audio.duration) ? audio.duration * 1_000 : 0;
    const positionMs = audio.currentTime * 1_000;
    this.elements.seek.value = String(Math.floor(positionMs));
    this.elements.seek.max = String(Math.floor(durationMs));
    this.elements.seek.style.setProperty(
      "--progress",
      `${progressPercent(positionMs, durationMs)}%`,
    );
    this.elements.timeLabel.textContent = `${formatTime(positionMs)} / ${formatTime(durationMs)}`;
  }

  private renderLibrary(): void {
    const list = this.elements.libraryList;
    list.replaceChildren();
    this.elements.libraryEmpty.hidden = this.books.length > 0;
    for (const book of this.books) {
      const item = document.createElement("li");
      const button = document.createElement("button");
      button.type = "button";
      button.className = "library-item";
      if (book.path === this.selected?.path) {
        button.setAttribute("aria-current", "true");
      }
      const heading = document.createElement("span");
      heading.className = "library-title";
      heading.textContent = book.title ?? fileName(book.path);
      const meta = document.createElement("span");
      meta.className = "library-meta";
      const ready = book.chapters.filter((chapter) => chapter.track?.available).length;
      meta.textContent = `${book.chapters.length} capítulo(s) · ${ready} listo(s) para escuchar`;
      button.append(heading, meta);
      button.addEventListener("click", () => void this.selectBook(book.path));
      item.append(button);
      list.append(item);
    }
  }

  private renderBook(book: BookView): void {
    this.elements.bookPanel.hidden = false;
    this.elements.bookTitle.textContent = book.title ?? fileName(book.path);
    const authors = book.authors.length > 0 ? book.authors.join(", ") : "Autor desconocido";
    const language = book.language ? ` · ${book.language}` : "";
    this.elements.bookMeta.textContent = `${authors}${language}`;
    this.elements.assembleButton.disabled = this.busy || book.chapters.length === 0;

    const list = this.elements.chapterList;
    list.replaceChildren();
    for (const chapter of book.chapters) {
      const item = document.createElement("li");
      item.className = "chapter";

      const info = document.createElement("div");
      info.className = "chapter-info";
      const title = document.createElement("h3");
      title.textContent = `${chapter.index}. ${chapter.title}`;
      const details = document.createElement("p");
      details.className = "meta";
      details.textContent = describeChapter(chapter);
      info.append(title, details);

      const actions = document.createElement("div");
      actions.className = "chapter-actions";

      if (chapter.state !== "ready") {
        const render = document.createElement("button");
        render.type = "button";
        render.textContent = "Renderizar";
        render.addEventListener("click", () => void this.renderChapter(chapter.index));
        actions.append(render);
      }

      if (chapter.track && chapter.track.available) {
        const play = document.createElement("button");
        play.type = "button";
        play.className = "primary";
        play.textContent =
          chapter.track.resume_ms === null ? "Reproducir" : "Reanudar";
        play.addEventListener("click", () => void this.startPlayback(book, chapter));
        actions.append(play);
      } else if (chapter.track) {
        const missing = document.createElement("span");
        missing.className = "warning";
        missing.textContent = "Archivo no encontrado";
        actions.append(missing);
      }

      item.append(info, actions);
      list.append(item);
    }
  }

  private renderOutline(outline: DocumentInfo): void {
    this.elements.outlinePanel.hidden = false;
    this.elements.bookPanel.hidden = true;
    this.elements.outlineTitle.textContent = outline.title ?? fileName(outline.path);
    const authors =
      outline.authors.length > 0 ? outline.authors.join(", ") : "Autor desconocido";
    this.elements.outlineMeta.textContent = `${authors} · ${outline.format.toUpperCase()} · ${outline.chapters.length} capítulo(s)`;
    const list = this.elements.outlineList;
    list.replaceChildren();
    for (const chapter of outline.chapters) {
      const item = document.createElement("li");
      item.className = "chapter";
      const info = document.createElement("div");
      info.className = "chapter-info";
      const title = document.createElement("h3");
      title.textContent = `${chapter.index}. ${chapter.title}`;
      const meta = document.createElement("p");
      meta.className = "meta";
      meta.textContent = "Pendiente de sintetizar";
      info.append(title, meta);

      const actions = document.createElement("div");
      actions.className = "chapter-actions";
      const render = document.createElement("button");
      render.type = "button";
      render.className = "primary";
      render.textContent = "Renderizar capítulo";
      render.addEventListener("click", () => void this.renderChapter(chapter.index));
      actions.append(render);

      item.append(info, actions);
      list.append(item);
    }
  }

  private closeOutline(): void {
    this.outline = null;
    this.elements.outlinePanel.hidden = true;
    if (this.selected) {
      this.elements.bookPanel.hidden = false;
    }
  }

  private setBusy(busy: boolean, message?: string): void {
    this.busy = busy;
    this.elements.importButton.disabled = busy;
    this.elements.assembleButton.disabled = busy || !this.selected;
    if (message) {
      this.showStatus(message);
    }
  }

  private showStatus(message: string): void {
    this.elements.status.textContent = message;
    this.elements.status.className = "status";
  }

  private showError(message: string): void {
    this.elements.status.textContent = message;
    this.elements.status.className = "status error";
    this.setBusy(false);
  }
}

function describeChapter(chapter: ChapterView): string {
  const state = chapterStateLabel(chapter.state);
  const fragments = `${chapter.fragments_validated}/${chapter.fragments_total} fragmento(s)`;
  const track = chapter.track;
  if (!track) {
    return `${state} · ${fragments}`;
  }
  const duration = formatTime(track.duration_ms);
  const resume =
    track.resume_ms === null ? "" : ` · ${resumeLabel(track.resume_ms)}`;
  return `${state} · ${fragments} · ${duration} · ${formatBytes(track.bytes)}${resume}`;
}

function formatBytes(bytes: number): string {
  if (bytes < 1_024) {
    return `${bytes} B`;
  }
  if (bytes < 1_024 * 1_024) {
    return `${(bytes / 1_024).toFixed(1)} KB`;
  }
  return `${(bytes / (1_024 * 1_024)).toFixed(1)} MB`;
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
