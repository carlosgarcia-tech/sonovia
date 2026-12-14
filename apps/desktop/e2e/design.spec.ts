import { expect, test } from "@playwright/test";

test("remembers the chosen theme across a reload", async ({ page }) => {
  await page.goto("/?mock=1&seeded=1");

  await page.getByRole("button", { name: "Apariencia" }).click();
  const drawer = page.locator("#drawer");
  await expect(drawer).toBeVisible();
  await drawer.locator('.th[data-k="cyber"]').click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "cyber");

  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "cyber");
  await page.getByRole("button", { name: "Apariencia" }).click();
  await expect(drawer.locator('.th[data-k="cyber"]')).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

test("the appearance panel is closed but inert until opened", async ({ page }) => {
  await page.goto("/?mock=1");

  const drawer = page.locator("#drawer");
  await expect(drawer).toHaveAttribute("inert", "");
  await expect(drawer).toBeHidden();

  await page.getByRole("button", { name: "Apariencia" }).click();
  await expect(drawer).not.toHaveAttribute("inert", "");
  await expect(drawer).toBeVisible();

  await page.getByRole("button", { name: "Cerrar", exact: true }).first().click();
  await expect(drawer).toHaveAttribute("inert", "");
  await expect(drawer).toBeHidden();
});

test("opens the voice simulation with the real chapter title", async ({ page }) => {
  await page.goto("/?mock=1&seeded=1");

  await page.locator("#chapter-list").getByRole("button", { name: "Reproducir" }).click();
  await page.locator("#deck").click();
  const dialog = page.locator("#voz-sim");
  await expect(dialog).toBeVisible();
  await expect(page.locator("#vozText")).toHaveValue("Capítulo 1: El comienzo.");
  await expect(page.locator("#vozTabs [role=tab]")).toHaveCount(5);
  await expect(page.locator("#vozChips")).toBeVisible();
  await page.getByRole("tab", { name: "3. Entonación" }).click();
  await expect(page.locator("#vozCanvas")).toBeVisible();

  await page.locator("#vozClose").click();
  await expect(dialog).toBeHidden();
});

test("draws the wave only while audio plays", async ({ page }) => {
  await page.goto("/?mock=1&seeded=1");

  await expect(page.locator("#onda canvas")).toHaveCount(0);
  await page.locator("#chapter-list").getByRole("button", { name: "Reproducir" }).click();

  await expect.poll(() => page.locator("#onda canvas").count()).toBeGreaterThan(0);
  await expect(page.locator("html")).toHaveAttribute("data-playing", "");

  await page.locator("#play-button").click();
  await expect(page.locator("html")).not.toHaveAttribute("data-playing", "");
});

test("keeps the wave still when motion is reduced", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/?mock=1&seeded=1");

  await page.locator("#chapter-list").getByRole("button", { name: "Reproducir" }).click();
  await expect(page.locator("html")).toHaveAttribute("data-playing", "");
  await expect(page.locator("#onda canvas")).toHaveCount(0);
});

test("fits inside a 720 × 520 window without sideways scrolling", async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 520 });
  await page.goto("/?mock=1&seeded=1");
  await page.locator("#chapter-list").getByRole("button", { name: "Reproducir" }).click();

  await expect(page.locator("#player")).toBeVisible();
  await expect(page.locator("#play-button")).toBeVisible();
  await expect(page.locator("#onda")).toBeVisible();

  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(1);
});
