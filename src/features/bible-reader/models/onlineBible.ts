import { z } from "zod";
import type { Edition } from "./bible";

/**
 * API.Bible contracts (mirrored from src-tauri/src/providers/api_bible.rs).
 * Optional and off by default (ADR-0009): the user brings their own key,
 * which stays in the system keychain. Only displayed text comes from
 * API.Bible; search and recognition always use a bundled edition.
 */

export const ONLINE_EDITION_PREFIX = "ab-";
/** Bundled edition used for search and recognition while an online version is open. */
export const LOCAL_FALLBACK_EDITION = "web";
export const API_BIBLE_FREE_CALLS_PER_MONTH = 5000;

export const onlineBibleSnapshotSchema = z.object({
  enabled: z.boolean(),
  keySaved: z.boolean(),
  callsThisSession: z.number().int().nonnegative(),
});
export type OnlineBibleSnapshot = z.infer<typeof onlineBibleSnapshotSchema>;

export const onlineVersionSchema = z.object({
  editionId: z.string(),
  abbreviation: z.string(),
  name: z.string(),
  description: z.string(),
  language: z.string(),
});
export type OnlineVersion = z.infer<typeof onlineVersionSchema>;

export const onlineChapterSchema = z.object({
  editionId: z.string(),
  book: z.string(),
  chapter: z.number().int(),
  verses: z.array(z.object({ number: z.number().int().positive(), text: z.string() })),
  copyright: z.string(),
});
export type OnlineChapter = z.infer<typeof onlineChapterSchema>;

export function isOnlineEdition(id: string): boolean {
  return id.startsWith(ONLINE_EDITION_PREFIX);
}

/** The bundled edition to search and match against for a reading edition. */
export function localEditionFor(id: string): string {
  return isOnlineEdition(id) ? LOCAL_FALLBACK_EDITION : id;
}

/** An online version shaped like a bundled edition for the reader's picker. */
export function toEdition(version: OnlineVersion): Edition {
  return {
    id: version.editionId,
    name: version.name,
    abbreviation: version.abbreviation,
    language: "en",
    year: 0,
    license: "Licensed text from API.Bible",
    rightsNotice: "Shown from API.Bible with your own key. Check the publisher's terms before projecting or broadcasting it.",
    source: "API.Bible (online)",
    sourceUrl: "https://api.bible",
    verseCount: 0,
    online: true,
  };
}
