import { describe, expect, it } from "vitest";
import { COMPACT_NAV_ITEMS, NAV_ITEMS, findActiveNavItem } from "./navigation";

describe("navigation", () => {
  it("resolves the active workspace, tolerating trailing slashes", () => {
    expect(findActiveNavItem("/")?.id).toBe("live");
    expect(findActiveNavItem("/bible")?.id).toBe("bible");
    expect(findActiveNavItem("/bible/")?.id).toBe("bible");
    expect(findActiveNavItem("/settings")?.id).toBe("settings");
    expect(findActiveNavItem("/guide/")?.id).toBe("guide");
    expect(findActiveNavItem("/unknown")).toBeUndefined();
  });

  it("has unique ids, routes and shortcuts", () => {
    const unique = (values: string[]) => new Set(values).size === values.length;
    expect(unique(NAV_ITEMS.map((i) => i.id))).toBe(true);
    expect(unique(NAV_ITEMS.map((i) => i.href))).toBe(true);
    expect(unique(NAV_ITEMS.map((i) => JSON.stringify(i.shortcut.chord)))).toBe(true);
  });

  it("navigation shortcuts never affect the audience", () => {
    expect(NAV_ITEMS.every((i) => !i.shortcut.affectsAudience)).toBe(true);
  });

  it("keeps the compact tab bar to six items; the Guide is reached from the header", () => {
    expect(COMPACT_NAV_ITEMS).toHaveLength(6);
    expect(COMPACT_NAV_ITEMS.some((i) => i.id === "guide")).toBe(false);
  });
});
