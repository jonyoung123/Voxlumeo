import { z } from "zod";

/**
 * UI preferences persisted in the webview's local storage.
 *
 * Scope is deliberately narrow: display preferences and onboarding state only.
 * Never add recognition results, transcripts, presented items or any other
 * activity here (AGENTS.md §6 "Session-only state"). Native-owned settings
 * (audio device, overlay port, providers) will live in a native preferences
 * file once their owning services exist — see docs/architecture ADR-0002.
 *
 * Theme is persisted separately by next-themes (key `voxlumeo.theme`) so that
 * it can be applied before first paint and follow OS changes.
 */

export const PREFERENCES_STORAGE_KEY = "voxlumeo.preferences";
export const THEME_STORAGE_KEY = "voxlumeo.theme";
/** Guard against unexpectedly large or corrupted storage entries. */
export const PREFERENCES_MAX_BYTES = 16 * 1024;

export const THEME_OPTIONS = ["system", "light", "dark"] as const;
export const LAYOUT_OPTIONS = ["auto", "desktop", "mobile"] as const;
export const TEXT_SCALE_OPTIONS = ["default", "large", "larger"] as const;
export const MOTION_OPTIONS = ["system", "reduce"] as const;

export type ThemePreference = (typeof THEME_OPTIONS)[number];
export type LayoutPreference = (typeof LAYOUT_OPTIONS)[number];
export type TextScalePreference = (typeof TEXT_SCALE_OPTIONS)[number];
export type MotionPreference = (typeof MOTION_OPTIONS)[number];

export const appearanceSchema = z.object({
  layout: z.enum(LAYOUT_OPTIONS).catch("auto"),
  textScale: z.enum(TEXT_SCALE_OPTIONS).catch("default"),
  motion: z.enum(MOTION_OPTIONS).catch("system"),
});

export const preferencesSchema = z.object({
  version: z.literal(1),
  appearance: appearanceSchema,
  onboarding: z.object({
    welcomeDismissed: z.boolean().catch(false),
  }),
});

export type AppearancePreferences = z.infer<typeof appearanceSchema>;
export type Preferences = z.infer<typeof preferencesSchema>;

export const DEFAULT_PREFERENCES: Preferences = Object.freeze({
  version: 1,
  appearance: { layout: "auto", textScale: "default", motion: "system" },
  onboarding: { welcomeDismissed: false },
}) as Preferences;

/**
 * Parse persisted preferences. Unknown/invalid fields fall back to defaults
 * individually; unparseable or oversized documents fall back entirely.
 */
export function parsePreferences(raw: string | null | undefined): Preferences {
  if (!raw || raw.length > PREFERENCES_MAX_BYTES) return structuredClone(DEFAULT_PREFERENCES);
  let json: unknown;
  try {
    json = JSON.parse(raw);
  } catch {
    return structuredClone(DEFAULT_PREFERENCES);
  }
  const candidate = {
    ...structuredClone(DEFAULT_PREFERENCES),
    ...(typeof json === "object" && json !== null ? json : {}),
  } as Record<string, unknown>;
  // Merge nested objects so a missing section keeps its defaults.
  for (const key of ["appearance", "onboarding"] as const) {
    const section = candidate[key];
    candidate[key] = {
      ...DEFAULT_PREFERENCES[key],
      ...(typeof section === "object" && section !== null ? section : {}),
    };
  }
  const result = preferencesSchema.safeParse(candidate);
  return result.success ? result.data : structuredClone(DEFAULT_PREFERENCES);
}
