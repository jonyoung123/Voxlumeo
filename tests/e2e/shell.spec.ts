import { expect, test, type Page } from "@playwright/test";

const ROUTES = [
  { path: "/", heading: "Live Workspace" },
  { path: "/music", heading: "Music" },
  { path: "/bible", heading: "Bible" },
  { path: "/books", heading: "Books" },
  { path: "/presentation", heading: "Presentation" },
  { path: "/settings", heading: "Settings" },
  { path: "/guide", heading: "Guide" },
];
const WIDTHS = [320, 390, 520, 768, 900, 1024, 1440];
const SHOTS = process.env.SCREENSHOT_DIR;

async function noHorizontalOverflow(page: Page) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(overflow, "horizontal overflow in px").toBeLessThanOrEqual(0);
}

for (const route of ROUTES) {
  test(`${route.path} renders without errors or overflow at all widths`, async ({ page }) => {
    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 800 });
      await page.goto(route.path);
      await expect(page.getByRole("heading", { level: 1, name: route.heading })).toBeVisible();
      await noHorizontalOverflow(page);
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/${route.heading.replace(/\s/g, "-")}-${width}.png`, fullPage: true });
    }
    expect(errors).toEqual([]);
  });
}

test("compact layout uses bottom navigation; desktop uses the sidebar", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 800 });
  await page.goto("/");
  const navs = page.getByRole("navigation", { name: "Workspaces" });
  await expect(navs.filter({ visible: true })).toHaveCount(1);
  await expect(page.getByRole("tablist", { name: "Workspace regions" })).toBeVisible();

  await page.setViewportSize({ width: 1440, height: 900 });
  await expect(navs.filter({ visible: true })).toHaveCount(1);
  await expect(page.getByRole("tablist", { name: "Workspace regions" })).toBeHidden();
  await expect(page.getByRole("region", { name: "Live input" })).toBeVisible();
  await expect(page.getByRole("region", { name: "Suggestions" })).toBeVisible();
  await expect(page.getByRole("region", { name: "Preview & program" })).toBeVisible();
});

test("layout and theme preferences apply before first paint after reload", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/settings");
  await page.getByRole("radiogroup", { name: "Theme" }).getByRole("radio", { name: "Dark" }).click();
  await page.getByRole("radiogroup", { name: "Layout" }).getByRole("radio", { name: /Compact/ }).click();
  await expect(page.locator("html")).toHaveAttribute("data-layout", "mobile");

  // Capture attributes as soon as the document is parsed, before hydration.
  await page.addInitScript(() => {
    document.addEventListener("DOMContentLoaded", () => {
      (window as unknown as { __early: unknown }).__early = {
        layout: document.documentElement.dataset.layout,
        dark: document.documentElement.classList.contains("dark"),
      };
    });
  });
  await page.reload();
  const early = await page.evaluate(() => (window as unknown as { __early: unknown }).__early);
  expect(early).toEqual({ layout: "mobile", dark: true });
  await expect(page.getByRole("tablist", { name: "Workspace regions" })).toHaveCount(0); // settings page
  await page.goto("/");
  await expect(page.getByRole("tablist", { name: "Workspace regions" })).toBeVisible();
});

test("keyboard: skip link, Alt+number navigation and visible focus", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/");
  await page.keyboard.press("Tab");
  const skip = page.getByRole("link", { name: "Skip to content" });
  await expect(skip).toBeFocused();
  await expect(skip).toBeVisible();
  await page.keyboard.press("Alt+Digit3");
  await expect(page).toHaveURL(/\/bible\/?$/);
  await expect(page.getByRole("heading", { level: 1, name: "Bible" })).toBeVisible();
});

test("status persists and recognition focus survives navigation", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/");
  await page.getByRole("button", { name: "Books" }).click();
  await expect(page.getByText("Music + Scripture only").first()).toBeVisible();
  await page.getByRole("navigation", { name: "Workspaces" }).filter({ visible: true }).getByRole("link", { name: /Music/ }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Music" })).toBeVisible();
  await expect(page.getByRole("list", { name: "Session status" })).toContainText("Mic off");
  await page.getByRole("navigation", { name: "Workspaces" }).filter({ visible: true }).getByRole("link", { name: /Live Workspace/ }).click();
  await expect(page.getByText("Music + Scripture only").first()).toBeVisible();
});

test("dark theme renders every workspace without errors", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  await page.addInitScript(() => localStorage.setItem("voxlumeo.theme", "dark"));
  for (const route of ROUTES) {
    for (const width of [390, 1440]) {
      await page.setViewportSize({ width, height: 900 });
      await page.goto(route.path);
      await expect(page.locator("html")).toHaveClass(/dark/);
      await expect(page.getByRole("heading", { level: 1, name: route.heading })).toBeVisible();
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/dark-${route.heading.replace(/\s/g, "-")}-${width}.png`, fullPage: true });
    }
  }
  expect(errors).toEqual([]);
});

test("Desktop layout forced on narrow windows never overflows and collapses to an icon rail", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.addInitScript(() =>
    localStorage.setItem(
      "voxlumeo.preferences",
      JSON.stringify({ version: 1, appearance: { layout: "desktop" }, onboarding: { welcomeDismissed: false } }),
    ),
  );
  for (const route of ROUTES) {
    for (const width of [320, 520, 900]) {
      await page.setViewportSize({ width, height: 800 });
      await page.goto(route.path);
      await expect(page.locator("html")).toHaveAttribute("data-layout", "desktop");
      await expect(page.getByRole("heading", { level: 1, name: route.heading })).toBeVisible();
      await noHorizontalOverflow(page);
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/forced-desktop-${route.heading.replace(/\s/g, "-")}-${width}.png`, fullPage: true });
    }
  }

  // Under 48rem the sidebar is an icon rail: links keep their accessible names.
  await page.setViewportSize({ width: 600, height: 800 });
  await page.goto("/");
  const sidebar = page.locator("aside");
  await expect(sidebar).toBeVisible();
  expect((await sidebar.boundingBox())!.width).toBeLessThan(90);
  await expect(sidebar.getByRole("link", { name: "Bible" })).toBeVisible();
  await page.setViewportSize({ width: 1100, height: 800 });
  expect((await sidebar.boundingBox())!.width).toBeGreaterThan(200);
  expect(errors).toEqual([]);
});

test("settings: deep link, two-pane on wide windows, list → detail when compact", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/settings#privacy");
  await expect(page.getByRole("heading", { level: 2, name: "Privacy" })).toBeVisible();
  const list = page.getByRole("navigation", { name: "Settings categories" });
  await expect(list).toBeVisible();
  await list.getByRole("link", { name: /About/ }).click();
  await expect(page).toHaveURL(/#about$/);
  await expect(page.getByRole("heading", { level: 2, name: "About" })).toBeVisible();
  await page.goBack();
  await expect(page.getByRole("heading", { level: 2, name: "Privacy" })).toBeVisible();

  await page.setViewportSize({ width: 390, height: 800 });
  await page.goto("/settings");
  await expect(list).toBeVisible();
  await expect(page.getByRole("heading", { level: 2 }).filter({ visible: true })).toHaveCount(0);
  await list.getByRole("link", { name: /Content & storage/ }).click();
  await expect(list).toBeHidden();
  await expect(page.getByRole("heading", { level: 2, name: "Content & storage" })).toBeFocused();
  await page.getByRole("link", { name: "All settings" }).click();
  await expect(list).toBeVisible();
  await expect(list.getByRole("link", { name: /Content & storage/ })).toBeFocused();
});

test("guide: reachable from a workspace's How to use link and from the compact header", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/bible");
  await page.getByRole("link", { name: "How to use" }).click();
  await expect(page).toHaveURL(/\/guide\/?#bible$/);
  await expect(page.getByRole("heading", { level: 2, name: "Read and find Scripture" })).toBeVisible();

  await page.setViewportSize({ width: 360, height: 780 });
  await page.goto("/");
  await page.getByRole("banner").getByRole("link", { name: "Guide" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Guide" })).toBeVisible();
  await expect(page.getByRole("navigation", { name: "Guides" })).toBeVisible();
  await page.getByRole("navigation", { name: "Guides" }).getByRole("link", { name: /Keyboard shortcuts/ }).click();
  await expect(page.getByRole("heading", { level: 2, name: "Keyboard shortcuts" })).toBeFocused();
});

test("live workspace: drag a divider to resize a column; the width is remembered", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/");
  const handle = page.getByRole("separator", { name: "Resize Live input" });
  await expect(handle).toBeVisible();

  const box = (await handle.boundingBox())!;
  const before = box.x;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 128, box.y + box.height / 2, { steps: 8 });
  await page.mouse.up();
  await expect(handle).toHaveAttribute("aria-valuenow", "28");

  await page.reload();
  await expect(page.getByRole("separator", { name: "Resize Live input" })).toHaveAttribute("aria-valuenow", "28");
  expect((await page.getByRole("separator", { name: "Resize Live input" }).boundingBox())!.x).toBeGreaterThan(before + 100);
  // Suggestions never gets squeezed off the page.
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);

  // Keyboard, then double-click reset.
  const sep = page.getByRole("separator", { name: "Resize Preview & program" });
  await sep.focus();
  await page.keyboard.press("ArrowLeft");
  await expect(sep).toHaveAttribute("aria-valuenow", "24");
  await sep.dblclick();
  await expect(sep).toHaveAttribute("aria-valuenow", "23");

  // Hidden in the tabbed layout.
  await page.setViewportSize({ width: 600, height: 900 });
  await expect(page.getByRole("separator", { name: "Resize Live input" })).toBeHidden();
});
