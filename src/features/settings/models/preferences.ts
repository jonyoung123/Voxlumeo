import { z } from "zod";

/**
 * UI preferences persisted in the webview's local storage.
 *
 * Scope is deliberately narrow: display, reading and audio-input choices and
 * onboarding state. Never add recognition results, transcripts, presented
 * items or any other activity here (AGENTS.md §6 "Session-only state").
 * The overlay's port/token live natively (they are needed before any window).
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
export const READING_SIZE_OPTIONS = ["s", "m", "l", "xl"] as const;
export const READING_WIDTH_OPTIONS = ["narrow", "normal", "wide"] as const;
export const READING_SPACING_OPTIONS = ["compact", "normal", "relaxed"] as const;

export type ThemePreference = (typeof THEME_OPTIONS)[number];
export type LayoutPreference = (typeof LAYOUT_OPTIONS)[number];
export type TextScalePreference = (typeof TEXT_SCALE_OPTIONS)[number];
export type MotionPreference = (typeof MOTION_OPTIONS)[number];

export const appearanceSchema = z.object({
  layout: z.enum(LAYOUT_OPTIONS).catch("auto"),
  textScale: z.enum(TEXT_SCALE_OPTIONS).catch("default"),
  motion: z.enum(MOTION_OPTIONS).catch("system"),
});

/** Reader display settings shared by the Bible, Music and Books readers. */
export const readingSchema = z.object({
  // Bundled ids ("web") or online versions ("ab-<API.Bible id>").
  edition: z.string().regex(/^[a-z0-9-]{1,48}$/).catch("web"),
  size: z.enum(READING_SIZE_OPTIONS).catch("m"),
  width: z.enum(READING_WIDTH_OPTIONS).catch("normal"),
  spacing: z.enum(READING_SPACING_OPTIONS).catch("normal"),
});

/** Preferred capture input. `deviceId: null` follows the system default. */
export const audioPreferencesSchema = z.object({
  deviceId: z.string().max(512).nullable().catch(null),
  gain: z.number().min(0.25).max(8).catch(1),
});

/**
 * Live Workspace column widths in rem (the operator drags the dividers).
 * The middle column (Suggestions) takes the rest.
 */
export const WORKSPACE_LIMITS = {
  input: { min: 15, max: 36, default: 20 },
  output: { min: 17, max: 44, default: 23 },
  /** Suggestions never get narrower than this. */
  middleMin: 18,
} as const;

export const workspaceSchema = z.object({
  inputWidth: z.number().min(WORKSPACE_LIMITS.input.min).max(WORKSPACE_LIMITS.input.max).catch(WORKSPACE_LIMITS.input.default),
  outputWidth: z.number().min(WORKSPACE_LIMITS.output.min).max(WORKSPACE_LIMITS.output.max).catch(WORKSPACE_LIMITS.output.default),
});

export const preferencesSchema = z.object({
  version: z.literal(1),
  appearance: appearanceSchema,
  reading: readingSchema,
  audio: audioPreferencesSchema,
  workspace: workspaceSchema,
  onboarding: z.object({
    welcomeDismissed: z.boolean().catch(false),
  }),
});

export type AppearancePreferences = z.infer<typeof appearanceSchema>;
export type ReadingPreferences = z.infer<typeof readingSchema>;
export type AudioPreferences = z.infer<typeof audioPreferencesSchema>;
export type WorkspacePreferences = z.infer<typeof workspaceSchema>;
export type Preferences = z.infer<typeof preferencesSchema>;

export const DEFAULT_PREFERENCES: Preferences = Object.freeze({
  version: 1,
  appearance: { layout: "auto", textScale: "default", motion: "system" },
  reading: { edition: "web", size: "m", width: "normal", spacing: "normal" },
  audio: { deviceId: null, gain: 1 },
  workspace: { inputWidth: WORKSPACE_LIMITS.input.default, outputWidth: WORKSPACE_LIMITS.output.default },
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
  for (const key of ["appearance", "reading", "audio", "workspace", "onboarding"] as const) {
    const section = candidate[key];
    candidate[key] = {
      ...DEFAULT_PREFERENCES[key],
      ...(typeof section === "object" && section !== null ? section : {}),
    };
  }
  const result = preferencesSchema.safeParse(candidate);
  return result.success ? result.data : structuredClone(DEFAULT_PREFERENCES);
}
