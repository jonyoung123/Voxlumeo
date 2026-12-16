import { describe, expect, it } from "vitest";
import { AUTO_FOCUS, describeFocus, isAutoFocus, onlyFocus, toggleFocusType } from "./contentType";

describe("recognition focus", () => {
  it("Auto enables every content type", () => {
    expect(isAutoFocus(AUTO_FOCUS)).toBe(true);
    expect(describeFocus(AUTO_FOCUS)).toMatch(/^Auto/);
  });

  it("toggles types and keeps canonical order", () => {
    const withoutMusic = toggleFocusType(AUTO_FOCUS, "music");
    expect(withoutMusic.enabled).toEqual(["scripture", "books"]);
    expect(toggleFocusType(withoutMusic, "music").enabled).toEqual(["music", "scripture", "books"]);
  });

  it("never allows an empty focus", () => {
    const scriptureOnly = onlyFocus("scripture");
    expect(toggleFocusType(scriptureOnly, "scripture")).toBe(scriptureOnly);
    expect(describeFocus(scriptureOnly)).toBe("Scripture only");
  });
});
