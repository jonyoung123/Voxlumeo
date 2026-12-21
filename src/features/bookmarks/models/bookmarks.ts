import { z } from "zod";

/**
 * User-created bookmarks: lightweight references the user explicitly saved.
 * No timestamps, counts or "last opened" data: bookmarks are not activity
 * tracking (AGENTS.md §6, §11).
 */
export const BOOKMARKS_STORAGE_KEY = "voxlumeo.bookmarks";
export const BOOKMARK_LIMIT = 200;
const MAX_BYTES = 64 * 1024;

export const bookmarkTargetSchema = z.discriminatedUnion("kind", [
  z.object({
    kind: z.literal("scripture"),
    book: z.string().max(8),
    chapter: z.number().int().positive(),
    verse: z.number().int().positive().nullable(),
  }),
  z.object({ kind: z.literal("song"), songId: z.string().max(64) }),
  z.object({
    kind: z.literal("book"),
    bookId: z.string().max(64),
    chapter: z.number().int().nonnegative(),
    paragraph: z.number().int().nonnegative(),
  }),
]);
export type BookmarkTarget = z.infer<typeof bookmarkTargetSchema>;

export const bookmarkSchema = z.object({
  id: z.string().max(200),
  label: z.string().max(200),
  target: bookmarkTargetSchema,
});
export type Bookmark = z.infer<typeof bookmarkSchema>;

const fileSchema = z.object({ version: z.literal(1), items: z.array(bookmarkSchema).max(BOOKMARK_LIMIT) });

/** Stable id: one bookmark per target. */
export function bookmarkId(target: BookmarkTarget): string {
  switch (target.kind) {
    case "scripture":
      return `scripture:${target.book}.${target.chapter}.${target.verse ?? 0}`;
    case "song":
      return `song:${target.songId}`;
    case "book":
      return `book:${target.bookId}.${target.chapter}.${target.paragraph}`;
  }
}

export function parseBookmarks(raw: string | null): Bookmark[] {
  if (!raw || raw.length > MAX_BYTES) return [];
  try {
    const parsed = fileSchema.safeParse(JSON.parse(raw));
    return parsed.success ? parsed.data.items : [];
  } catch {
    return [];
  }
}

export function serializeBookmarks(items: readonly Bookmark[]): string {
  return JSON.stringify({ version: 1, items: items.slice(0, BOOKMARK_LIMIT) });
}
