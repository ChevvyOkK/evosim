import { readFile } from "node:fs/promises";
import { expect, test, type Page } from "@playwright/test";

const stat = (page: Page, name: string) => page.getByRole("region", { name: "Популяция", exact: true })
  .locator(".stat-row").filter({ has: page.getByText(name, { exact: true }) }).locator("dd");

async function replay(page: Page, seed: string) {
  await page.getByLabel("Seed", { exact: true }).fill(seed);
  await page.getByRole("button", { name: "Сбросить мир" }).click();
  await expect(stat(page, "Тик")).toHaveText("0");
  await expect(page.getByRole("img", { name: /Численность.*Тики с 0 по 0/ })).toBeVisible();
  await page.getByLabel("До тика").fill("600");
  await page.getByRole("button", { name: "Запустить прогон" }).click();
  await expect(stat(page, "Тик")).toHaveText("600");
  await expect(page.getByRole("img", { name: /Численность.*Тики с 0 по 600/ })).toBeVisible();
  await expect(page.getByRole("img", { name: /Среднее поколение.*Тики с 0 по 600/ })).toBeVisible();
  const [download] = await Promise.all([
    page.waitForEvent("download"), page.getByRole("button", { name: "Скачать JSON" }).click(),
  ]);
  expect(download.suggestedFilename()).toBe(`evosim-seed-${seed}-tick-600.json`);
  return JSON.parse(await readFile(await download.path(), "utf8"));
}

test("seed replay and chart checkpoints are independent of playback speed", async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 850 });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Сбросить мир" })).toBeEnabled();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);

  const first = await replay(page, "42");
  await page.getByRole("button", { name: "4×" }).click();
  expect(await replay(page, "42")).toEqual(first);
  const different = await replay(page, "43");
  expect(different.final).not.toEqual(first.final);
  expect(first.samples.map((sample: { tick: number }) => sample.tick)).toEqual(
    Array.from({ length: 21 }, (_, index) => index * 30),
  );
  for (const sample of first.samples) {
    expect(sample.population).toBe(first.initialPopulation + sample.births - sample.deaths);
  }
});

test("a failed WASM download shows an error and retry starts the simulation", async ({ page }) => {
  await page.route(/\.wasm(?:\?|$)/, (route) => route.abort(), { times: 1 });
  await page.goto("/");
  await expect(page.getByRole("alert")).toContainText("Не удалось запустить симуляцию");
  await page.getByRole("button", { name: "Повторить загрузку" }).click();
  await expect(stat(page, "Тик")).toHaveText("0");
  await expect(page.getByRole("button", { name: "Продолжить" })).toBeEnabled();
});
