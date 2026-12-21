import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

/**
 * Automated accessibility audit (axe-core, WCAG 2.0/2.1/2.2 A and AA rules)
 * of every route in both themes at desktop and phone widths. Automated
 * checks catch only part of WCAG; manual keyboard and screen-reader checks
 * are recorded separately in docs/architecture/quality-audit.md.
 */
const ROUTES = ["/", "/music", "/bible", "/books", "/presentation", "/settings", "/settings#recognition", "/guide", "/audience"];
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];

for (const theme of ["light", "dark"] as const) {
  for (const width of [1280, 375]) {
    test(`axe: no WCAG A/AA violations (${theme}, ${width}px)`, async ({ page }) => {
      await page.addInitScript((t) => localStorage.setItem("voxlumeo.theme", t), theme);
      await page.setViewportSize({ width, height: 900 });
      const report: string[] = [];
      for (const route of ROUTES) {
        await page.goto(route);
        await page.waitForLoadState("networkidle");
        const result = await new AxeBuilder({ page }).withTags(TAGS).analyze();
        for (const v of result.violations) {
          report.push(`${route} [${v.impact}] ${v.id}: ${v.help} — ${v.nodes.map((n) => n.target.join(" ")).slice(0, 3).join(" | ")}`);
        }
      }
      expect(report, report.join("\n")).toEqual([]);
    });
  }
}
