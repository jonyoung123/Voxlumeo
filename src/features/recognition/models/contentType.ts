import { BookOpen, Library, Music, type LucideIcon } from "lucide-react";

/** The three recognisable content families. */
export const CONTENT_TYPES = ["music", "scripture", "books"] as const;
export type ContentType = (typeof CONTENT_TYPES)[number];

export const CONTENT_TYPE_META: Record<ContentType, { label: string; icon: LucideIcon }> = {
  music: { label: "Music", icon: Music },
  scripture: { label: "Scripture", icon: BookOpen },
  books: { label: "Books", icon: Library },
};

/**
 * Recognition focus for the shared engine. "Auto" means every enabled content
 * type; any non-empty subset is a custom focus. An empty focus is invalid.
 */
export interface RecognitionFocus {
  enabled: readonly ContentType[];
}

export const AUTO_FOCUS: RecognitionFocus = Object.freeze({ enabled: CONTENT_TYPES });

export function isAutoFocus(focus: RecognitionFocus): boolean {
  return CONTENT_TYPES.every((type) => focus.enabled.includes(type));
}

/** Toggle a type, refusing to leave the focus empty. Keeps canonical order. */
export function toggleFocusType(focus: RecognitionFocus, type: ContentType): RecognitionFocus {
  const has = focus.enabled.includes(type);
  if (has && focus.enabled.length === 1) return focus;
  const nextSet = new Set(focus.enabled);
  if (has) nextSet.delete(type);
  else nextSet.add(type);
  return { enabled: CONTENT_TYPES.filter((t) => nextSet.has(t)) };
}

export function onlyFocus(type: ContentType): RecognitionFocus {
  return { enabled: [type] };
}

export function describeFocus(focus: RecognitionFocus): string {
  if (isAutoFocus(focus)) return "Auto — music, Scripture and books";
  return `${focus.enabled.map((t) => CONTENT_TYPE_META[t].label).join(" + ")} only`;
}
