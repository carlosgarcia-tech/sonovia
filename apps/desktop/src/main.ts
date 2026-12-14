import "@fontsource/bricolage-grotesque/800.css";
import "@fontsource/figtree/400.css";
import "@fontsource/figtree/600.css";
import "@fontsource/figtree/700.css";
import "@fontsource/jetbrains-mono/400.css";
import "@fontsource/cinzel/700.css";
import "@fontsource/cinzel/900.css";
import "@fontsource/rajdhani/700.css";
import "@fontsource/roboto-slab/700.css";
import "@fontsource/unifrakturcook/700.css";

import { App, collectElements } from "./app";
import { Appearance } from "./appearance";
import { createBackend } from "./api";
import { createEffects } from "./effects";
import { createVoiceView } from "./voice-sim/view";
import { attachAudioWave } from "./wave";

async function main(): Promise<void> {
  const status = document.getElementById("status");
  try {
    const backend = await createBackend();
    const appearance = new Appearance();
    appearance.start();
    const app = new App(backend, collectElements(), {
      onBookChange: (path) => appearance.setBook(path),
    });
    createEffects({
      enabled: () => appearance.tiltEnabled(),
      book: element("book", HTMLElement),
      stage: element("stage", HTMLElement),
      player: element("player", HTMLElement),
      character: element("char", HTMLElement),
    });
    createVoiceView({ chapter: () => app.currentChapter() }).bind();
    await app.start();
    const path = app.selectedBookPath();
    if (path) {
      appearance.setBook(path);
    }
    const audio = document.getElementById("audio");
    const player = document.getElementById("player");
    const wave = document.getElementById("onda");
    if (audio instanceof HTMLAudioElement && player && wave) {
      attachAudioWave({ audio, container: wave, player });
    }
  } catch (error) {
    if (status) {
      status.className = "status error";
      status.textContent =
        error instanceof Error ? error.message : "No se pudo iniciar Sonovia.";
    }
  }
}

void main();

function element<T extends HTMLElement>(id: string, constructor: { new (): T }): T {
  const found = document.getElementById(id);
  if (!(found instanceof constructor)) {
    throw new Error(`Falta el elemento #${id} en la interfaz`);
  }
  return found;
}
