import { App, collectElements } from "./app";
import { createBackend } from "./api";

async function main(): Promise<void> {
  const status = document.getElementById("status");
  try {
    const backend = await createBackend();
    const app = new App(backend, collectElements());
    await app.start();
  } catch (error) {
    if (status) {
      status.className = "status error";
      status.textContent =
        error instanceof Error ? error.message : "No se pudo iniciar Sonovia.";
    }
  }
}

void main();
