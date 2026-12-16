import { describe, expect, it } from "vitest";
import { PREFERENCES_STORAGE_KEY } from "../models/preferences";
import { applyAppearanceToDocument, buildAppearanceBootScript } from "./appearanceDom";

function runBootScript() {
  // The script is inlined into <head>; evaluate it the same way.
  new Function(buildAppearanceBootScript())();
}

describe("appearance boot script", () => {
  it("applies stored, whitelisted values before hydration", () => {
    localStorage.setItem(
      PREFERENCES_STORAGE_KEY,
      JSON.stringify({ version: 1, appearance: { layout: "mobile", textScale: "larger", motion: "reduce" } }),
    );
    runBootScript();
    const { dataset } = document.documentElement;
    expect(dataset.layout).toBe("mobile");
    expect(dataset.textScale).toBe("larger");
    expect(dataset.motion).toBe("reduce");
  });

  it("ignores values outside the whitelist", () => {
    localStorage.setItem(
      PREFERENCES_STORAGE_KEY,
      JSON.stringify({ appearance: { layout: "<script>", textScale: 3, motion: "reduce" } }),
    );
    runBootScript();
    expect(document.documentElement.dataset.layout).toBeUndefined();
    expect(document.documentElement.dataset.textScale).toBeUndefined();
    expect(document.documentElement.dataset.motion).toBe("reduce");
  });

  it("never throws on corrupt storage", () => {
    localStorage.setItem(PREFERENCES_STORAGE_KEY, "{oops");
    expect(runBootScript).not.toThrow();
  });
});

describe("applyAppearanceToDocument", () => {
  it("writes all appearance attributes", () => {
    applyAppearanceToDocument({ layout: "desktop", textScale: "large", motion: "system" });
    expect(document.documentElement.getAttribute("data-layout")).toBe("desktop");
    expect(document.documentElement.getAttribute("data-text-scale")).toBe("large");
    expect(document.documentElement.getAttribute("data-motion")).toBe("system");
  });
});
