import { describe, expect, it } from "vitest";
import { parsePreferences } from "@/features/settings/models/preferences";
import { resizeColumn } from "./columns";

const widths = { inputWidth: 20, outputWidth: 23 };

describe("Live Workspace column widths", () => {
  it("keeps each side column within its limits", () => {
    expect(resizeColumn(widths, "input", 5, null).inputWidth).toBe(15);
    expect(resizeColumn(widths, "input", 99, null).inputWidth).toBe(36);
    expect(resizeColumn(widths, "output", 30.13, null)).toEqual({ inputWidth: 20, outputWidth: 30.25 });
  });

  it("never squeezes Suggestions below its minimum", () => {
    // 80rem available: 80 − 23 − 18 − 2 = 37, so the input column stops at 36 (its own max) …
    expect(resizeColumn(widths, "input", 40, 80).inputWidth).toBe(36);
    // … and at 70rem it stops at 27.
    expect(resizeColumn(widths, "input", 40, 70).inputWidth).toBe(27);
  });

  it("older saved preferences without widths get the defaults", () => {
    const prefs = parsePreferences(JSON.stringify({ version: 1, appearance: { layout: "desktop" } }));
    expect(prefs.workspace).toEqual({ inputWidth: 20, outputWidth: 23 });
    const bad = parsePreferences(JSON.stringify({ version: 1, workspace: { inputWidth: 999, outputWidth: "x" } }));
    expect(bad.workspace).toEqual({ inputWidth: 20, outputWidth: 23 });
  });
});
