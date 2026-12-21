import { expect, test } from "@playwright/test";

test("Bible reads bundled editions offline and crosses book boundaries", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/bible");
  await expect(page.getByRole("button", { name: /In the beginning, God created the heavens and the earth/ })).toBeVisible();
  await page.getByRole("combobox", { name: "Edition" }).selectOption("kjv");
  await expect(page.getByRole("button", { name: /In the beginning God created the heaven and the earth/ })).toBeVisible();
  await page.getByRole("combobox", { name: "Book" }).selectOption("MAL");
  await page.getByRole("combobox", { name: "Chapter" }).selectOption("4");
  await page.getByRole("button", { name: "Next chapter" }).click();
  await expect(page.getByRole("heading", { level: 2, name: /Matthew 1/ })).toBeVisible();
});

test("Music lists the bundled public-domain hymns", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/music");
  await page.getByRole("button", { name: /Amazing Grace/ }).click();
  await expect(page.getByText("How sweet the sound", { exact: false }).first()).toBeVisible();
});

test("Books opens a bundled public-domain book", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/books");
  await page.getByRole("button", { name: /Orthodoxy/ }).click();
  await expect(page.getByRole("combobox", { name: "Chapter" })).toBeVisible();
  await expect(page.getByText(/Public domain in the United States/)).toBeVisible();
});

test("the audience route shows no operator UI, text or errors", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("/audience");
  await expect(page.locator("main")).toBeVisible();
  expect((await page.locator("body").innerText()).trim()).toBe("");
  await expect(page.getByRole("navigation")).toHaveCount(0);
  await expect(page.getByRole("button")).toHaveCount(0);
  expect(errors).toEqual([]);
});
