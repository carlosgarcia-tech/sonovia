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
  await expect(page.locator("#chapter-list").getByText("Listo")).toBeVisible();

  await page.getByRole("button", { name: "Ensamblar audiolibro" }).click();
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
  await expect(page.locator("#chapter-list").getByText("Reanudar en 0:07")).toBeVisible();
  await page.locator("#chapter-list").getByRole("button", { name: "Reanudar" }).click();

  await expect.poll(() => audio.evaluate((element) => (element as HTMLAudioElement).currentTime)).toBeGreaterThan(6.9);
  await expect(page.locator("#player-resume")).toContainText("Reanudar en 0:07");
});

test("reports an import failure instead of hiding it", async ({ page }) => {
  await page.goto("/?mock=1&fail=inspect");
  await page.getByRole("button", { name: "Importar libro" }).click();

  await expect(page.locator("#status")).toHaveClass(/error/);
  await expect(page.locator("#status")).toContainText("E_DOC_PARSE");
  await expect(page.locator("#outline-panel")).toBeHidden();
});
