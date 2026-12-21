import type { ReadingPreferences } from "./preferences";

const SIZE = { s: "text-base", m: "text-lg", l: "text-xl", xl: "text-2xl" } as const;
const WIDTH = { narrow: "max-w-[34rem]", normal: "max-w-[44rem]", wide: "max-w-[60rem]" } as const;
const SPACING = { compact: "leading-normal", normal: "leading-relaxed", relaxed: "leading-loose" } as const;

/** Tailwind classes for a reading surface. */
export function readingClasses(prefs: ReadingPreferences): string {
  return `${SIZE[prefs.size]} ${WIDTH[prefs.width]} ${SPACING[prefs.spacing]}`;
}
