"use client";

import { useEffect, useState } from "react";
import { localEditionFor } from "@/features/bible-reader/models/onlineBible";
import type { BibleBook } from "@/features/bible-reader/models/bible";
import { bibleData } from "@/features/bible-reader/services/bibleData";
import type { ScriptureRef } from "../models/program";
import { previewContent } from "./presentationStore";

/** Native passages are limited to 40 verses. */
export const MAX_PREVIEW_VERSES = 40;

export interface ReferenceDraft {
  book: string;
  chapter: number;
  verseStart: number;
  verseEnd: number;
}

/** Keep a draft inside the book's chapters and the chapter's verses. */
export function clampDraft(draft: ReferenceDraft, chapters: number | null, verses: number | null): ReferenceDraft {
  const chapter = Math.max(1, Math.min(Math.trunc(draft.chapter) || 1, chapters ?? Number.MAX_SAFE_INTEGER));
  const lastVerse = verses ?? Number.MAX_SAFE_INTEGER;
  const verseStart = Math.max(1, Math.min(Math.trunc(draft.verseStart) || 1, lastVerse));
  const verseEnd = Math.max(verseStart, Math.min(Math.trunc(draft.verseEnd) || verseStart, lastVerse, verseStart + MAX_PREVIEW_VERSES - 1));
  return { book: draft.book, chapter, verseStart, verseEnd };
}

/**
 * Change the book, chapter or verses of a Scripture item in preview. Book
 * and chapter limits come from the bundled catalogue; verse counts from the
 * matching local edition (the native side checks again). Applying only
 * changes the private preview.
 */
export function useReferenceEditor(ref: ScriptureRef) {
  // Fields hold what the operator typed ("" while retyping); limits apply
  // when the passage is shown. `verseEnd: null` keeps the original span, so
  // typing only the first verse moves the whole range.
  const span = Math.max(0, ref.verseEnd - ref.verseStart);
  const [fields, setFields] = useState<{ book: string; chapter: string; verseStart: string; verseEnd: string | null }>({
    book: ref.book,
    chapter: String(ref.chapter),
    verseStart: String(ref.verseStart),
    verseEnd: null,
  });
  const [books, setBooks] = useState<BibleBook[]>([]);
  const [verseCount, setVerseCount] = useState<{ key: string; count: number } | null>(null);
  const local = localEditionFor(ref.edition);
  const chapterNumber = Math.max(1, Math.trunc(Number(fields.chapter)) || 1);

  useEffect(() => {
    let cancelled = false;
    bibleData.books().then(
      (list) => !cancelled && setBooks(list),
      () => undefined,
    );
    return () => {
      cancelled = true;
    };
  }, []);

  const key = `${local}/${fields.book}/${chapterNumber}`;
  useEffect(() => {
    let cancelled = false;
    bibleData.book(local, fields.book).then(
      (chapters) => {
        if (cancelled) return;
        const verses = chapters[chapterNumber - 1] ?? [];
        let count = verses.length;
        while (count > 0 && !verses[count - 1]) count -= 1;
        setVerseCount({ key, count });
      },
      () => undefined,
    );
    return () => {
      cancelled = true;
    };
  }, [local, fields.book, chapterNumber, key]);

  const book = books.find((b) => b.code === fields.book) ?? null;
  const verses = verseCount?.key === key && verseCount.count > 0 ? verseCount.count : null;
  const start = Math.trunc(Number(fields.verseStart)) || 1;
  const end = fields.verseEnd === null ? start + span : Math.trunc(Number(fields.verseEnd)) || start;
  const draft = clampDraft({ book: fields.book, chapter: chapterNumber, verseStart: start, verseEnd: end }, book?.chapters ?? null, verses);
  const changed =
    draft.book !== ref.book || draft.chapter !== ref.chapter || draft.verseStart !== ref.verseStart || draft.verseEnd !== ref.verseEnd;

  return {
    /** What the fields show. */
    fields: { ...fields, verseEnd: fields.verseEnd ?? String(start + span) },
    /** The passage that Show will preview (within the limits). */
    draft,
    books,
    chapters: book?.chapters ?? null,
    verses,
    changed,
    setBook: (code: string) => setFields({ book: code, chapter: "1", verseStart: "1", verseEnd: "1" }),
    setChapter: (chapter: string) => setFields((f) => ({ ...f, chapter, verseStart: "1", verseEnd: "1" })),
    setVerseStart: (verseStart: string) => setFields((f) => ({ ...f, verseStart })),
    setVerseEnd: (verseEnd: string) => setFields((f) => ({ ...f, verseEnd })),
    /** To the end of the chapter (up to 40 verses from the first verse). */
    toEndOfChapter: () => setFields((f) => ({ ...f, verseEnd: String(verses ?? end) })),
    apply: () =>
      previewContent({
        kind: "scripture",
        edition: ref.edition,
        book: draft.book,
        chapter: draft.chapter,
        verseStart: draft.verseStart,
        verseEnd: draft.verseEnd,
      }),
  };
}
