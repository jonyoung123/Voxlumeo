import { describe, expect, it } from "vitest";
import { DEFAULT_PREFERENCES, PREFERENCES_MAX_BYTES, parsePreferences } from "./preferences";
import { createLocalPreferencesRepository } from "../services/preferencesRepository";

describe("parsePreferences", () => {
  it("returns defaults for missing, corrupt or oversized input", () => {
    expect(parsePreferences(null)).toEqual(DEFAULT_PREFERENCES);
    expect(parsePreferences("{not json")).toEqual(DEFAULT_PREFERENCES);
    expect(parsePreferences("[]")).toEqual(DEFAULT_PREFERENCES);
    expect(parsePreferences(" ".repeat(PREFERENCES_MAX_BYTES + 1))).toEqual(DEFAULT_PREFERENCES);
  });

  it("keeps valid fields and replaces invalid ones individually", () => {
    const parsed = parsePreferences(
      JSON.stringify({ version: 1, appearance: { layout: "mobile", textScale: "huge" }, onboarding: {} }),
    );
    expect(parsed.appearance).toEqual({ layout: "mobile", textScale: "default", motion: "system" });
    expect(parsed.onboarding.welcomeDismissed).toBe(false);
  });

  it("drops unknown keys so nothing unexpected is persisted back", () => {
    const parsed = parsePreferences(JSON.stringify({ ...DEFAULT_PREFERENCES, history: ["John 3:16"] }));
    expect(parsed).not.toHaveProperty("history");
  });

  it("returns a fresh copy, never the frozen default", () => {
    expect(parsePreferences(null)).not.toBe(DEFAULT_PREFERENCES);
  });
});

describe("local preferences repository", () => {
  it("round-trips through storage", () => {
    const repo = createLocalPreferencesRepository(window.localStorage);
    const next = { ...DEFAULT_PREFERENCES, appearance: { layout: "desktop", textScale: "large", motion: "reduce" } } as const;
    repo.save(next);
    expect(repo.load()).toEqual(next);
  });

  it("works without storage (SSR) and when storage throws", () => {
    expect(createLocalPreferencesRepository(null).load()).toEqual(DEFAULT_PREFERENCES);
    const throwing = {
      getItem: () => {
        throw new Error("denied");
      },
      setItem: () => {
        throw new Error("full");
      },
    };
    const repo = createLocalPreferencesRepository(throwing);
    expect(repo.load()).toEqual(DEFAULT_PREFERENCES);
    expect(() => repo.save(DEFAULT_PREFERENCES)).not.toThrow();
  });
});
