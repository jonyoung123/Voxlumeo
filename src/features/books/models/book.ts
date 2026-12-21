import { z } from "zod";
import { contentSourceSchema, highlightsSchema, matchMethodSchema, matchQualitySchema } from "@/core/models/match";

/**
 * Book library contracts (mirrors src-tauri/src/content/books.rs). Chapters
 * and paragraphs are zero-based positions in the extracted text: Voxlumeo
 * does not infer print page numbers from reflowable editions.
 */
export const bookMetaSchema = z.object({
  id: z.string(),
  title: z.string(),
  author: z.string(),
  translator: z.string().nullish(),
  language: z.string().nullish(),
  year: z.number().int().nullish(),
  edition: z.string().nullish(),
  rights: z.string(),
  sourceUrl: z.string().nullish(),
  source: contentSourceSchema.catch("bundled"),
  chapterCount: z.number().int(),
  paragraphCount: z.number().int(),
});
export type BookMeta = z.infer<typeof bookMetaSchema>;

export const bookChapterViewSchema = z.object({
  book: bookMetaSchema,
  chapter: z.number().int(),
  title: z.string(),
  paragraphs: z.array(z.string()),
  chapterTitles: z.array(z.string()),
});
export type BookChapterView = z.infer<typeof bookChapterViewSchema>;

export const bookHitSchema = z.object({
  bookId: z.string(),
  title: z.string(),
  author: z.string(),
  chapter: z.number().int(),
  chapterTitle: z.string(),
  paragraph: z.number().int(),
  excerpt: z.string(),
  highlights: highlightsSchema,
  method: matchMethodSchema,
  quality: matchQualitySchema,
});
export type BookHit = z.infer<typeof bookHitSchema>;

/** Bundled static files (browser preview reading). */
export const bookManifestSchema = z.object({ version: z.literal(1), books: z.array(bookMetaSchema) });
export const bookDocSchema = bookMetaSchema.extend({
  chapters: z.array(z.object({ title: z.string(), paragraphs: z.array(z.string()) })),
});
export type BookDoc = z.infer<typeof bookDocSchema>;

export function chapterViewFromDoc(doc: BookDoc, chapter: number): BookChapterView | null {
  const ch = doc.chapters[chapter];
  if (!ch) return null;
  const { chapters, ...book } = doc;
  return { book, chapter, title: ch.title, paragraphs: ch.paragraphs, chapterTitles: chapters.map((c) => c.title) };
}

export interface ParagraphSelection {
  start: number;
  end: number;
}

/** Native limit for one presented book passage. */
export const MAX_PASSAGE_PARAGRAPHS = 10;

export function selectParagraph(current: ParagraphSelection | null, index: number, extend: boolean): ParagraphSelection {
  if (!extend || !current) return { start: index, end: index };
  const start = Math.min(current.start, index);
  const end = Math.max(current.end, index);
  return { start, end: Math.min(end, start + MAX_PASSAGE_PARAGRAPHS - 1) };
}

export function formatPassage(chapterTitle: string, selection: ParagraphSelection): string {
  const range = selection.end > selection.start ? `¶ ${selection.start + 1}–${selection.end + 1}` : `¶ ${selection.start + 1}`;
  return `${chapterTitle}, ${range}`;
}

export const BOOK_IMPORT_ACCEPT = ".txt,.epub,text/plain,application/epub+zip";
