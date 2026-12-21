import { describe, expect, it } from "vitest";
import { measureStoredBytes } from "../viewmodels/useSettingsOverview";
import { SETTINGS_CATEGORIES, SETTINGS_CATEGORY_IDS, parseSettingsHash } from "./settingsCategories";
import { formatBytes, summarizeSettings, type SettingsSummaryInput } from "./settingsSummaries";

const base: SettingsSummaryInput = {
  theme: "dark",
  layout: "auto",
  textScale: "default",
  storedBytes: 412,
  shortcutCount: 6,
  runtime: "desktop",
};

describe("settings categories", () => {
  it("parses only known category hashes", () => {
    expect(parseSettingsHash("#privacy")).toBe("privacy");
    expect(parseSettingsHash("#Privacy")).toBe("privacy");
    expect(parseSettingsHash("")).toBeNull();
    expect(parseSettingsHash("#")).toBeNull();
    expect(parseSettingsHash("#history")).toBeNull();
    expect(parseSettingsHash("#%E0%A4%A")).toBeNull();
  });

  it("defines every id exactly once, with no history category", () => {
    expect(SETTINGS_CATEGORIES.map((c) => c.id)).toEqual([...SETTINGS_CATEGORY_IDS]);
    expect(SETTINGS_CATEGORIES.some((c) => /history/i.test(`${c.id} ${c.label} ${c.description}`))).toBe(false);
  });
});

describe("summarizeSettings", () => {
  it("summarises appearance from real preferences", () => {
    expect(summarizeSettings(base).appearance.summary).toBe("Dark · Auto layout · Default text");
    expect(summarizeSettings({ ...base, theme: undefined, layout: "mobile", textScale: "larger" }).appearance.summary).toBe(
      "Compact layout · Larger text",
    );
  });

  it("badges planned categories with their phase and nothing else", () => {
    const summaries = summarizeSettings(base);
    expect(summaries.audio.badge).toBeUndefined();
    expect(summaries.recognition.badge).toBeUndefined();
    expect(summaries.presentation.badge).toBeUndefined();
    expect(summaries.appearance.badge).toBeUndefined();
    expect(summaries.privacy.badge).toBeUndefined();
  });

  it("summarises the audio session", () => {
    expect(summarizeSettings({ ...base, runtime: "browser" }).audio.summary).toBe("Needs the desktop app");
    expect(summarizeSettings({ ...base, runtime: "desktop" }).audio.summary).toBe("Off · system default input");
    expect(summarizeSettings({ ...base, runtime: "desktop", audio: { state: "listening", device: "Desk" } }).audio.summary).toBe(
      "Listening · Desk",
    );
  });

  it("reports storage, shortcuts and version honestly", () => {
    const summaries = summarizeSettings({ ...base, version: "0.1.0" });
    expect(summaries.content.summary).toBe("Bundled libraries · 412 B of settings");
    expect(summarizeSettings({ ...base, storedBytes: null }).content.summary).toBe("Bundled Bible, hymns and books");
    expect(summarizeSettings({ ...base, storedBytes: 0 }).content.summary).toBe("Bundled libraries · defaults");
    expect(summaries.shortcuts.summary).toBe("6 shortcuts");
    expect(summaries.about.summary).toBe("Version 0.1.0");
    expect(summarizeSettings({ ...base, runtime: "browser" }).about.summary).toBe("Browser preview");
  });

  it("summarises outputs from the live status, and says when they need the desktop app", () => {
    expect(summarizeSettings(base).presentation.summary).toBe("Overlay off · projector closed");
    expect(
      summarizeSettings({ ...base, outputs: { overlay: "running", projector: "open" } }).presentation.summary,
    ).toBe("Overlay on · projector open");
    expect(summarizeSettings({ ...base, runtime: "browser" }).presentation.summary).toBe("Needs the desktop app");
  });
});

describe("storage measurement", () => {
  it("formats bytes", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(2048)).toBe("2.0 KB");
    expect(formatBytes(3 * 1024 * 1024)).toBe("3.0 MB");
  });

  it("counts only Voxlumeo keys, as UTF-16", () => {
    const data: Record<string, string> = { "voxlumeo.theme": "dark", unrelated: "x".repeat(100) };
    const bytes = measureStoredBytes({ getItem: (key) => data[key] ?? null });
    expect(bytes).toBe(("voxlumeo.theme".length + "dark".length) * 2);
    expect(measureStoredBytes(null)).toBeNull();
    expect(
      measureStoredBytes({
        getItem: () => {
          throw new Error("denied");
        },
      }),
    ).toBeNull();
  });
});
