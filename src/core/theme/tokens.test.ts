import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

/**
 * Verifies WCAG AA contrast for the semantic token pairs the UI actually uses,
 * in both themes, straight from src/styles/tokens.css (the single source).
 */
const css = readFileSync(join(process.cwd(), "src/styles/tokens.css"), "utf8");

function block(selector: string): Record<string, string> {
  const start = css.indexOf(`${selector} {`);
  if (start < 0) throw new Error(`selector ${selector} not found`);
  const body = css.slice(start, css.indexOf("\n}", start));
  const vars: Record<string, string> = {};
  for (const match of body.matchAll(/--vx-([a-z-]+):\s*(#[0-9a-f]{6})\b/gi)) {
    vars[match[1]] = match[2].toLowerCase();
  }
  return vars;
}

const light = block(":root");
const dark = { ...light, ...block(".dark") };

function luminance(hex: string): number {
  const channels = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const [r, g, b] = channels.map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

// [foreground, background] pairs rendered as normal-size text.
const TEXT_PAIRS: [string, string][] = [
  ["fg", "canvas"],
  ["fg", "surface"],
  ["fg", "surface-sunken"],
  ["fg", "surface-raised"],
  ["fg-muted", "canvas"],
  ["fg-muted", "surface"],
  ["fg-muted", "surface-sunken"],
  ["accent-fg", "surface"],
  ["accent-fg", "canvas"],
  ["accent-fg", "accent-soft"],
  ["on-accent", "accent"],
  ["on-accent", "accent-hover"],
  ["on-discovery", "discovery"],
  ["on-live", "live"],
  ["live-fg", "surface"],
  ["warning-fg", "warning-soft"],
  ["success-fg", "surface"],
  ["fg", "accent-soft"],
  ["on-stage", "stage"],
  ["on-stage-muted", "stage"],
  ["stage-accent", "stage"],
];

describe.each([
  ["light", light],
  ["dark", dark],
])("%s theme tokens", (_name, tokens) => {
  it.each(TEXT_PAIRS)("%s on %s meets WCAG AA (4.5:1)", (fg, bg) => {
    expect(tokens[fg], `missing --vx-${fg}`).toBeDefined();
    expect(tokens[bg], `missing --vx-${bg}`).toBeDefined();
    expect(contrast(tokens[fg], tokens[bg])).toBeGreaterThanOrEqual(4.5);
  });

  it("focus ring is visible against the canvas (3:1 non-text)", () => {
    expect(contrast(tokens.focus, tokens.canvas)).toBeGreaterThanOrEqual(3);
  });
});

describe("brand palette", () => {
  it("uses the official guideline colours", () => {
    expect(light.fg).toBe("#14182b"); // Midnight Ink
    expect(light.accent).toBe("#5947d7"); // Signal Violet
    expect(light.discovery).toBe("#b7f4d1"); // Lume Mint
    expect(light.canvas).toBe("#f5f4fb"); // Soft Paper
    expect(light["fg-muted"]).toBe("#596174"); // Slate
    expect(light.border).toBe("#dedfe8");
    expect(dark["surface-raised"]).toBe("#252a40");
  });

  it("never pairs mint text with a white surface (guideline rule)", () => {
    expect(light["success-fg"]).not.toBe(light.discovery);
  });
});
