import { z } from "zod";
import { contentSourceSchema, highlightsSchema, matchMethodSchema, matchQualitySchema } from "@/core/models/match";

/**
 * Song library contracts (mirrors src-tauri/src/content/songs.rs). Bundled
 * hymns are public domain (public/data/hymns/hymns.json); imported songs are
 * the user's own authorized TXT/LRC/SongSelect files or pasted lyrics stored by the native library.
 */
export const sectionKindSchema = z.enum(["verse", "chorus", "bridge", "other"]);
export type SectionKind = z.infer<typeof sectionKindSchema>;

export const songSectionSchema = z.object({
  id: z.string(),
  label: z.string(),
  kind: sectionKindSchema.catch("other"),
  lines: z.array(z.string()),
});
export type SongSection = z.infer<typeof songSectionSchema>;

export const songSchema = z.object({
  id: z.string(),
  title: z.string(),
  authors: z.array(z.string()),
  year: z.number().int().nullish(),
  rights: z.string(),
  source: contentSourceSchema.catch("bundled"),
  sections: z.array(songSectionSchema),
  order: z.array(z.string()).default([]),
  timedLines: z.array(z.object({ timeMs: z.number(), text: z.string() })).nullish(),
  /** Writers, © and CCLI numbers (SongSelect imports); shown with the lyrics. */
  credit: z.string().nullish(),
});
export type Song = z.infer<typeof songSchema>;

export const songSummarySchema = z.object({
  id: z.string(),
  title: z.string(),
  authors: z.array(z.string()),
  source: contentSourceSchema,
  sectionCount: z.number().int(),
  hasTiming: z.boolean(),
});
export type SongSummary = z.infer<typeof songSummarySchema>;

export const songHitSchema = z.object({
  songId: z.string(),
  title: z.string(),
  authors: z.array(z.string()),
  matchedOn: z.enum(["title", "lyrics"]),
  sectionId: z.string().nullable(),
  sectionLabel: z.string().nullable(),
  excerpt: z.string(),
  highlights: highlightsSchema,
  method: matchMethodSchema,
  quality: matchQualitySchema,
});
export type SongHit = z.infer<typeof songHitSchema>;

export const hymnFileSchema = z.object({
  version: z.literal(1),
  notice: z.string(),
  songs: z.array(songSchema),
});

export function summarizeSong(song: Song): SongSummary {
  return {
    id: song.id,
    title: song.title,
    authors: song.authors,
    source: song.source,
    sectionCount: song.sections.length,
    hasTiming: Boolean(song.timedLines?.length),
  };
}

/**
 * The sung order: `order` (section ids, repeats allowed) when present and
 * valid, otherwise the sections as written. Unknown ids are skipped.
 */
export function arrangement(song: Song): SongSection[] {
  const byId = new Map(song.sections.map((s) => [s.id, s]));
  const ordered = song.order.flatMap((id) => {
    const section = byId.get(id);
    return section ? [section] : [];
  });
  return ordered.length > 0 ? ordered : song.sections;
}

/** Case-insensitive title/author filter for the library list (not lyric search). */
export function filterSongs<T extends { title: string; authors: string[] }>(songs: readonly T[], filter: string): T[] {
  const needle = filter.trim().toLowerCase();
  if (!needle) return [...songs];
  return songs.filter(
    (s) => s.title.toLowerCase().includes(needle) || s.authors.some((a) => a.toLowerCase().includes(needle)),
  );
}

export const SONG_IMPORT_ACCEPT = ".txt,.lrc,.usr,text/plain";

/** Longest pasted lyrics accepted (characters); matches the 2,000-line cap in spirit. */
export const MAX_PASTED_LYRICS = 60_000;

/** The file name pasted lyrics are imported under (plain-text rules, SongSelect text detected). */
export const PASTED_LYRICS_FILE = "pasted-lyrics.txt";
