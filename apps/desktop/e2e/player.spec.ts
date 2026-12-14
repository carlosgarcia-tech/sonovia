import { expect, test } from "@playwright/test";

test("imports, renders, assembles and resumes a chapter", async ({ page }) => {
  await page.goto("/?mock=1");

  await expect(page.locator("#library-empty")).toBeVisible();
  await page.getByRole("button", { name: "Importar libro" }).click();

  await expect(page.locator("#outline-panel")).toBeVisible();
  await expect(page.locator("#outline-title")).toHaveText("Relato de prueba");
  await expect(page.locator("#outline-list li")).toHaveCount(2);

  await page.locator("#outline-list").getByRole("button", { name: "Renderizar capítulo" }).first().click();

  await expect(page.locator("#book-panel")).toBeVisible();
  await expect(page.locator("#library-list li")).toHaveCount(1);
  await expect(page.locator("#chapter-list li")).toHaveCount(2);
  await expect(page.locator("#chapter-list").getByText("Falta ensamblar")).toBeVisible();
  await page.getByRole("button", { name: "Ensamblar audiolibro" }).click();
  await expect(page.locator("#chapter-list").getByText("Listo para escuchar")).toBeVisible();
  await expect(page.locator("#chapter-list").getByRole("button", { name: "Reproducir" })).toBeVisible();

  await page.locator("#chapter-list").getByRole("button", { name: "Reproducir" }).click();
  const audio = page.locator("#audio");
  await expect.poll(() => audio.evaluate((element) => (element as HTMLAudioElement).currentTime)).toBeGreaterThan(0.5);
  await expect(page.locator("#player")).toBeVisible();
  await expect(page.locator("#play-button")).toHaveText("Pausar");

  await audio.evaluate((element) => {
    const media = element as HTMLAudioElement;
    media.currentTime = 7;
    media.pause();
  });
  await expect(page.locator("#player-resume")).toContainText("Guardado en 0:07");

  await page.locator(".library-item").click();
  await expect(page.locator("#chapter-list").getByRole("button", { name: "Reanudar" })).toBeVisible();
  await page.locator("#chapter-list").getByRole("button", { name: "Reanudar" }).click();

  await expect.poll(() => audio.evaluate((element) => (element as HTMLAudioElement).currentTime)).toBeGreaterThan(6.9);
  await expect(page.locator("#player-state")).toHaveText("Reproduciendo");
});

test("switches voice, remembers it and labels every chapter", async ({ page }) => {
  await page.goto("/?mock=1&seeded=1");
  const select = page.locator("#engine-select");
  await expect(select).toHaveValue("edge");
  await expect(select).toBeEnabled();
  await expect(page.locator("#chapter-list li").first()).toContainText(
    "En línea (Edge) · es-MX-DaliaNeural",
  );
  await expect(page.locator("#engine-notice")).toBeVisible();

  await select.selectOption("local");
  await expect(select).toHaveValue("local");
  await expect(page.locator("#status-text")).toHaveText("Voz: Sin conexión (CPU).");
  await expect(page.locator("#engine-notice")).toBeHidden();

  // The shell remembers the choice, so a reload starts in the same voice.
  await page.reload();
  await expect(select).toHaveValue("local");
  await expect(page.locator("#engine-notice")).toBeHidden();
  await expect(page.locator("#chapter-list li").first()).toContainText(
    "Sin conexión (CPU) · es_MX-claude-high",
  );

  // A new chapter is synthesized with the voice that is selected now.
  await page
    .locator("#chapter-list li")
    .nth(1)
    .getByRole("button", { name: "Renderizar" })
    .click();
  await expect(page.locator("#chapter-list li").nth(1)).toContainText(
    "Sin conexión (CPU) · es_MX-claude-high / en_US-libritts_r-medium",
  );
});

test("restores the previous voice when the switch fails", async ({ page }) => {
  await page.goto("/?mock=1&seeded=1&fail=engine");
  const select = page.locator("#engine-select");
  await expect(select).toHaveValue("edge");

  await select.selectOption("local");

  await expect(page.locator("#status")).toHaveClass(/error/);
  await expect(page.locator("#status")).toContainText("E_CONFIG");
  await expect(select).toHaveValue("edge");
  await expect(select).toBeEnabled();
});

test("downloads the offline voices before switching", async ({ page }) => {
  await page.goto("/?mock=1&seeded=1&models=missing&delay=10");
  const select = page.locator("#engine-select");
  const dialog = page.locator("#download-dialog");
  await expect(select).toHaveValue("edge");

  await select.selectOption("local");
  await expect(dialog).toBeVisible();
  await expect(page.locator("#download-intro")).toContainText("149 MB");

  await page.getByRole("button", { name: "Descargar" }).click();
  await expect(page.locator("#download-progress")).toBeVisible();
  await expect(page.locator("#download-detail")).toContainText("Descargando");

  await expect(select).toHaveValue("local");
  await expect(page.locator("#status-text")).toHaveText("Voz: Sin conexión (CPU).");
  await expect(dialog).toBeHidden();
  await expect(select).toBeEnabled();
});

test("cancelling the download keeps the previous voice", async ({ page }) => {
  await page.goto("/?mock=1&seeded=1&models=missing&delay=80");
  const select = page.locator("#engine-select");

  await select.selectOption("local");
  await page.getByRole("button", { name: "Descargar" }).click();
  await expect(page.locator("#download-detail")).toContainText("Descargando");
  await page.getByRole("button", { name: "Cancelar" }).click();

  await expect(page.locator("#download-dialog")).toBeHidden();
  await expect(select).toHaveValue("edge");
  await expect(page.locator("#status-text")).toHaveText("Descarga cancelada.");
});

test("offers a retry when the model download fails", async ({ page }) => {
  await page.goto("/?mock=1&seeded=1&models=missing&fail=download");
  const select = page.locator("#engine-select");

  await select.selectOption("local");
  await page.getByRole("button", { name: "Descargar" }).click();

  await expect(page.locator("#download-error")).toContainText("E_MODEL_NETWORK");
  await expect(page.getByRole("button", { name: "Reintentar" })).toBeVisible();
  await page.getByRole("button", { name: "Cerrar" }).click();

  await expect(page.locator("#download-dialog")).toBeHidden();
  await expect(select).toHaveValue("edge");
  await expect(select).toBeEnabled();
});

test("offers the download when a local render has no models", async ({ page }) => {
  await page.goto("/?mock=1&seeded=1&models=missing&engine=local&delay=10");
  await expect(page.locator("#engine-select")).toHaveValue("local");

  await page
    .locator("#chapter-list li")
    .nth(1)
    .getByRole("button", { name: "Renderizar" })
    .click();
  await expect(page.locator("#download-dialog")).toBeVisible();

  await page.getByRole("button", { name: "Descargar" }).click();
  await expect(page.locator("#download-dialog")).toBeHidden();
  await expect(page.locator("#status-text")).toContainText("Capítulo listo");
  await expect(page.locator("#chapter-list li").nth(1)).toContainText(
    "Sin conexión (CPU)",
  );
});

test("reports an import failure instead of hiding it", async ({ page }) => {
  await page.goto("/?mock=1&fail=inspect");
  await page.getByRole("button", { name: "Importar libro" }).click();

  await expect(page.locator("#status")).toHaveClass(/error/);
  await expect(page.locator("#status")).toContainText("E_DOC_PARSE");
  await expect(page.locator("#outline-panel")).toBeHidden();
});

test("clears the waiting message when the file picker is cancelled", async ({ page }) => {
  await page.goto("/?mock=1&cancel=1");
  await page.getByRole("button", { name: "Importar libro" }).click();

  await expect(page.locator("#status-text")).toHaveText("");
  await expect(page.locator("#import-button")).toBeEnabled();
});

test("shows real fragment progress and locks the other render actions", async ({
  page,
}) => {
  await page.goto("/?mock=1&seeded=1&delay=400&fragments=12");
  await expect(page.locator("#chapter-list li")).toHaveCount(2);

  const chapter = page.locator("#chapter-list li").nth(1);
  await chapter.getByRole("button", { name: "Renderizar" }).click();

  await expect(page.locator("#status-progress")).toBeVisible();
  const progress = chapter.locator("progress");
  await expect(progress).toBeVisible();
  // The first poll already knows the total; later polls advance the value.
  await expect(progress).toHaveAttribute("value", /[1-9]/);
  await expect(page.locator("#status-detail")).toContainText("de 12 fragmentos");

  await expect(page.getByRole("button", { name: "Ensamblar audiolibro" })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Importar libro" })).toBeDisabled();
  await expect(page.locator("#engine-select")).toBeDisabled();
  await expect(
    page.locator("#chapter-list li").first().getByRole("button", { name: "Reproducir" }),
  ).toBeEnabled();

  await expect(page.locator("#status-text")).toHaveText(/Capítulo listo/);
  await expect(page.getByRole("button", { name: "Ensamblar audiolibro" })).toBeEnabled();
  await expect(page.locator("#status-progress")).toBeHidden();
});

test("a double click starts only one render", async ({ page }) => {
  await page.goto("/?mock=1&seeded=1&delay=200&fragments=5");
  await expect(page.locator("#chapter-list li")).toHaveCount(2);

  const button = page
    .locator("#chapter-list li")
    .nth(1)
    .getByRole("button", { name: "Renderizar" });
  await button.evaluate((element) => {
    (element as HTMLButtonElement).click();
    (element as HTMLButtonElement).click();
  });

  await expect(page.locator("#status-text")).toHaveText(/Capítulo listo/);
  await expect(page.locator("#status")).not.toHaveClass(/error/);
});

test("a render failure unlocks the controls", async ({ page }) => {
  await page.goto("/?mock=1&fail=render");
  await page.getByRole("button", { name: "Importar libro" }).click();
  await page
    .locator("#outline-list")
    .getByRole("button", { name: "Renderizar capítulo" })
    .first()
    .click();

  await expect(page.locator("#status")).toHaveClass(/error/);
  await expect(page.locator("#status")).toContainText("E_TTS_NETWORK");
  await expect(page.getByRole("button", { name: "Importar libro" })).toBeEnabled();
  await expect(
    page.locator("#outline-list").getByRole("button", { name: "Renderizar capítulo" }).first(),
  ).toBeEnabled();
});

test("selecting a library book dismisses the import outline", async ({ page }) => {
  await page.goto("/?mock=1&books=2&seeded=1");
  await expect(page.locator("#library-list li")).toHaveCount(2);

  await page.getByRole("button", { name: "Importar libro" }).click();
  await expect(page.locator("#outline-panel")).toBeVisible();

  await page.locator("#library-list li").nth(1).getByRole("button").click();
  await expect(page.locator("#outline-panel")).toBeHidden();
  await expect(page.locator("#book-panel")).toBeVisible();
  await expect(page.locator("#book-title")).toHaveText("Otro relato");
});

test("the player stays usable while a chapter renders", async ({ page }) => {
  await page.goto("/?mock=1&seeded=1&delay=400&fragments=8");
  await expect(page.locator("#chapter-list li")).toHaveCount(2);

  await page
    .locator("#chapter-list li")
    .nth(1)
    .getByRole("button", { name: "Renderizar" })
    .click();
  await expect(page.getByRole("button", { name: "Ensamblar audiolibro" })).toBeDisabled();

  await page
    .locator("#chapter-list li")
    .first()
    .getByRole("button", { name: "Reproducir" })
    .click();
  await expect(page.locator("#player")).toBeVisible();
  await expect(page.locator("#player-state")).toHaveText("Reproduciendo");
  await expect(page.getByRole("button", { name: "Ensamblar audiolibro" })).toBeDisabled();

  await expect(page.locator("#status-text")).toHaveText(/Capítulo listo/);
  await expect(page.getByRole("button", { name: "Ensamblar audiolibro" })).toBeEnabled();
});

test("shows the third-party licenses from the footer", async ({ page }) => {
  await page.goto("/?mock=1");
  const dialog = page.locator("#licenses-dialog");
  await expect(dialog).toBeHidden();

  await page.getByRole("button", { name: "Licencias de terceros" }).click();
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText("GPL-3.0-or-later");
  await expect(dialog).toContainText("es_MX-claude-high · Apache-2.0");
  await expect(dialog).toContainText("en_US-libritts_r-medium · CC BY 4.0");
  await expect(dialog).toContainText("sherpa-onnx · Apache-2.0");
  await expect(dialog).toContainText("espeak-ng · GPL-3.0-or-later");

  await page.getByRole("button", { name: "Cerrar" }).click();
  await expect(dialog).toBeHidden();
});

test("finishing a chapter keeps the audio of the previous voice", async ({ page }) => {
  await page.goto("/?mock=1&profile=local&engine=edge&delay=10");
  const row = page.locator("#chapter-list li").first();
  await expect(row).toContainText("Sin conexión (CPU)");
  await expect(row).toContainText("Incompleto · 1/2");
  await row.getByRole("button", { name: "Reintentar" }).click();

  const dialog = page.locator("#completion-dialog");
  await expect(dialog).toBeVisible();
  await expect(page.locator("#completion-intro")).toContainText("Sin conexión (CPU)");
  await expect(page.locator("#completion-intro")).toContainText("En línea (Edge)");
  await expect(page.locator("#completion-finish-warning")).toContainText(
    "El audio ya generado no se toca",
  );

  await page.getByRole("button", { name: "Terminar con la voz anterior" }).click();

  await expect(dialog).toBeHidden();
  await expect(page.locator("#status-text")).toContainText("Capítulo listo");
  await expect(page.locator("#status-text")).toContainText("1 nuevos");
  await expect(row).toContainText("Sin conexión (CPU)");
  await expect(row.getByText("Falta ensamblar")).toBeVisible();
});

test("restarting a chapter replaces its audio with the current voice", async ({ page }) => {
  await page.goto("/?mock=1&profile=local&engine=edge&delay=10");
  const row = page.locator("#chapter-list li").first();
  await expect(row).toContainText("Sin conexión (CPU)");
  await row.getByRole("button", { name: "Reintentar" }).click();

  const dialog = page.locator("#completion-dialog");
  await expect(dialog).toBeVisible();
  await expect(page.locator("#completion-restart-warning")).toContainText(
    "Se borrará el audio ya generado de este capítulo",
  );
  await page.getByRole("button", { name: "Rehacer completo" }).click();

  await expect(dialog).toBeHidden();
  await expect(page.locator("#status-text")).toContainText("2 nuevos");
  await expect(row).toContainText("En línea (Edge)");
  await expect(row.getByText("Falta ensamblar")).toBeVisible();
});

test("cancelling the completion dialog leaves the chapter alone", async ({ page }) => {
  await page.goto("/?mock=1&profile=local&engine=edge");
  const row = page.locator("#chapter-list li").first();
  await row.getByRole("button", { name: "Reintentar" }).click();

  const dialog = page.locator("#completion-dialog");
  await expect(dialog).toBeVisible();
  await page.getByRole("button", { name: "Cancelar" }).click();

  await expect(dialog).toBeHidden();
  await expect(page.locator("#status-text")).toHaveText(
    "No se cambió nada: el capítulo sigue como estaba.",
  );
  await expect(row).toContainText("Incompleto · 1/2");
  await expect(row).toContainText("Sin conexión (CPU)");
});

test("finishing a local chapter offers the download instead of Edge", async ({ page }) => {
  await page.goto("/?mock=1&profile=local&engine=edge&models=missing");
  const row = page.locator("#chapter-list li").first();
  await row.getByRole("button", { name: "Reintentar" }).click();

  await expect(page.locator("#completion-dialog")).toBeVisible();
  await page.getByRole("button", { name: "Terminar con la voz anterior" }).click();

  await expect(page.locator("#download-dialog")).toBeVisible();
  await expect(page.locator("#download-intro")).toContainText("149 MB");
  await expect(page.locator("#completion-dialog")).toBeHidden();
  await page.getByRole("button", { name: "Ahora no" }).click();

  await expect(page.locator("#download-dialog")).toBeHidden();
  await expect(page.locator("#status")).toHaveClass(/error/);
  await expect(page.locator("#status")).toContainText("E_LOCAL_MODEL");
  await expect(row).toContainText("Sin conexión (CPU)");
  await expect(row).toContainText("Incompleto · 1/2");
});
