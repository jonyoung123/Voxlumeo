import type { ShortcutDefinition } from "@/core/keyboard/shortcuts";

/**
 * Output shortcuts. Every one is operator-initiated and unambiguous: the
 * ones that change what the audience sees use a modifier and say so
 * (`affectsAudience`). All are suppressed while typing.
 */
export const OUTPUT_SHORTCUTS = {
  takeLive: {
    id: "output.take",
    label: "Take preview live",
    chord: { code: "Enter", mod: true },
    affectsAudience: true,
  },
  programNext: {
    id: "output.next",
    label: "Next line or verse (live)",
    chord: { code: "ArrowRight", alt: true },
    affectsAudience: true,
  },
  programPrevious: {
    id: "output.previous",
    label: "Previous line or verse (live)",
    chord: { code: "ArrowLeft", alt: true },
    affectsAudience: true,
  },
  blank: {
    id: "output.blank",
    label: "Blank or restore output",
    chord: { code: "KeyB", alt: true },
    affectsAudience: true,
  },
  lock: {
    id: "output.lock",
    label: "Lock or unlock output",
    chord: { code: "KeyL", alt: true },
    affectsAudience: false,
  },
  previewNext: {
    id: "preview.next",
    label: "Next block in preview",
    chord: { code: "ArrowDown", alt: true },
    affectsAudience: false,
  },
  previewPrevious: {
    id: "preview.previous",
    label: "Previous block in preview",
    chord: { code: "ArrowUp", alt: true },
    affectsAudience: false,
  },
} as const satisfies Record<string, ShortcutDefinition>;

export const OUTPUT_SHORTCUT_LIST: readonly ShortcutDefinition[] = Object.values(OUTPUT_SHORTCUTS);
