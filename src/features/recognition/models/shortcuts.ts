import type { ShortcutDefinition } from "@/core/keyboard/shortcuts";

/**
 * Suggestion shortcuts act on the top suggestion in the current list. None
 * of them changes what the audience sees; Go live stays a deliberate click
 * (or Preview, then Take live).
 */
export const SUGGESTION_SHORTCUTS = {
  previewTop: {
    id: "suggestion.preview",
    label: "Preview the top suggestion",
    chord: { code: "KeyP", alt: true },
    affectsAudience: false,
  },
  dismissTop: {
    id: "suggestion.dismiss",
    label: "Dismiss the top suggestion",
    chord: { code: "KeyD", alt: true },
    affectsAudience: false,
  },
} as const satisfies Record<string, ShortcutDefinition>;

export const SUGGESTION_SHORTCUT_LIST: readonly ShortcutDefinition[] = Object.values(SUGGESTION_SHORTCUTS);
