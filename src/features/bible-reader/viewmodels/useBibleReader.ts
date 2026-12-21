"use client";

import { useCallback, useEffect, useMemo, useState } from "react";
import { AppError } from "@/core/errors/appError";
import { createStore, useStore } from "@/core/utils/createStore";
import type { ContentRef } from "@/features/presentation/models/program";
import { useReadingPreferences } from "@/features/settings/viewmodels/useReadingPreferences";
import {
  chapterVerses,
  clampSelection,
  formatReference,
  selectVerse,
  stepChapter,
  type BibleBook,
  type Edition,
  type Verse,
  type VerseSelection,
} from "../models/bible";
import { isOnlineEdition, toEdition, type OnlineChapter } from "../models/onlineBible";
import { bibleData } from "../services/bibleData";
import { onlineBibleService } from "../services/onlineBibleService";
import { useOnlineBible } from "./useOnlineBible";

/**
 * Where the reader is. Session-only (survives navigation, never written to
 * disk): Voxlumeo keeps no reading history. Bookmarks are the only saved
 * references, and only when the user creates them.
 */
interface ReaderPosition {
  book: string;
  chapter: number;
  selection: VerseSelection | null;
  /** Verse to scroll to after the chapter renders (search results). */
  focusVerse: number | null;
}

const START: ReaderPosition = { book: "GEN", chapter: 1, selection: null, focusVerse: null };
export const readerStore = createStore<ReaderPosition>(START);

export function openInReader(book: string, chapter: number, selection: VerseSelection | null = null): void {
  readerStore.setState({ book, chapter, selection: selection && clampSelection(selection), focusVerse: selection?.start ?? null });
}

type Status = "loading" | "ready" | "error";

export interface BibleReaderViewModel {
  status: Status;
  error: string | null;
  editions: Edition[];
  edition: Edition | null;
  books: BibleBook[];
  book: BibleBook | null;
  chapter: number;
  verses: Verse[];
  selection: VerseSelection | null;
  focusVerse: number | null;
  /** "John 3:16–17" for the selection, or "John 3" without one. */
  label: string;
  selectionRef: ContentRef | null;
  canStep: { previous: boolean; next: boolean };
  setEdition: (id: string) => void;
  goTo: (book: string, chapter: number) => void;
  step: (delta: 1 | -1) => void;
  select: (verse: number, extend: boolean) => void;
  adjustEnd: (delta: 1 | -1) => void;
  clearSelection: () => void;
  selectedText: () => string;
  consumeFocus: () => void;
  /** Rights line for an online (API.Bible) version; null for bundled editions. */
  notice: string | null;
}

export function useBibleReader(): BibleReaderViewModel {
  const [prefs, updatePrefs] = useReadingPreferences();
  const position = useStore(readerStore);
  const [localEditions, setEditions] = useState<Edition[]>([]);
  const [books, setBooks] = useState<BibleBook[]>([]);
  const [chapters, setChapters] = useState<{ key: string; data: string[][] } | null>(null);
  const [onlineChapter, setOnlineChapter] = useState<{ key: string; data: OnlineChapter } | null>(null);
  const [loadError, setLoadError] = useState<{ key: string; message: string } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const online = useOnlineBible();

  useEffect(() => {
    let cancelled = false;
    Promise.all([bibleData.editions(), bibleData.books()])
      .then(([e, b]) => {
        if (cancelled) return;
        setEditions(e);
        setBooks(b);
      })
      .catch((err) => !cancelled && setError(AppError.from(err).message));
    return () => {
      cancelled = true;
    };
  }, []);

  const onlineVersions = online.versions;
  const editions = useMemo(
    () => [...localEditions, ...(onlineVersions ?? []).map(toEdition)],
    [localEditions, onlineVersions],
  );
  // An online reading edition whose list is still loading: wait for it
  // instead of briefly showing (and fetching) a bundled edition.
  const waitingForOnline =
    isOnlineEdition(prefs.edition) && online.enabled && online.keySaved && onlineVersions === null && !online.error;
  const edition = waitingForOnline
    ? null
    : (editions.find((e) => e.id === prefs.edition) ?? localEditions[0] ?? null);
  const book = books.find((b) => b.code === position.book) ?? null;
  const isOnline = Boolean(edition?.online);
  const key = edition && book ? `${edition.id}/${book.code}` : null;
  const onlineKey = isOnline && key ? `${key}/${position.chapter}` : null;

  useEffect(() => {
    if (!edition || !book || edition.online) return;
    let cancelled = false;
    const loadKey = `${edition.id}/${book.code}`;
    bibleData
      .book(edition.id, book.code)
      .then((data) => !cancelled && setChapters({ key: loadKey, data }))
      .catch((err) => !cancelled && setLoadError({ key: loadKey, message: AppError.from(err).message }));
    return () => {
      cancelled = true;
    };
  }, [edition, book]);

  useEffect(() => {
    if (!onlineKey || !edition || !book) return;
    let cancelled = false;
    onlineBibleService
      .chapter(edition.id, book.code, position.chapter)
      .then((data) => !cancelled && setOnlineChapter({ key: onlineKey, data }))
      .catch((err) => !cancelled && setLoadError({ key: onlineKey, message: AppError.from(err).message }));
    return () => {
      cancelled = true;
    };
  }, [onlineKey, edition, book, position.chapter]);

  const verses = useMemo<Verse[]>(() => {
    if (onlineKey) return onlineChapter?.key === onlineKey ? onlineChapter.data.verses : [];
    return chapters && chapters.key === key ? chapterVerses(chapters.data, position.chapter) : [];
  }, [onlineKey, onlineChapter, chapters, key, position.chapter]);

  const currentError = error ?? (loadError && (loadError.key === key || loadError.key === onlineKey) ? loadError.message : null);
  const loaded = onlineKey ? onlineChapter?.key === onlineKey : Boolean(chapters && chapters.key === key);
  const status: Status = currentError ? "error" : loaded ? "ready" : "loading";
  const notice = isOnline
    ? onlineChapter?.key === onlineKey && onlineChapter?.data.copyright
      ? `${onlineChapter.data.copyright} Text from API.Bible.`
      : "Text from API.Bible."
    : null;
  const selection = position.selection;

  const goTo = useCallback((code: string, chapter: number) => {
    readerStore.setState({ book: code, chapter, selection: null, focusVerse: null });
  }, []);

  const step = useCallback(
    (delta: 1 | -1) => {
      const next = stepChapter(books, readerStore.getState(), delta);
      if (next) goTo(next.book, next.chapter);
    },
    [books, goTo],
  );

  const select = useCallback((verse: number, extend: boolean) => {
    readerStore.setState((p) => ({ ...p, selection: clampSelection(selectVerse(p.selection, verse, extend)), focusVerse: null }));
  }, []);

  const lastVerse = verses.at(-1)?.number ?? 1;
  const adjustEnd = useCallback(
    (delta: 1 | -1) => {
      readerStore.setState((p) => {
        if (!p.selection) return p;
        const end = Math.min(Math.max(p.selection.end + delta, p.selection.start), lastVerse);
        return { ...p, selection: clampSelection({ start: p.selection.start, end }) };
      });
    },
    [lastVerse],
  );

  const label = book ? formatReference(book.name, position.chapter, selection) : "";
  const selectionRef: ContentRef | null =
    selection && edition && book
      ? { kind: "scripture", edition: edition.id, book: book.code, chapter: position.chapter, verseStart: selection.start, verseEnd: selection.end }
      : null;

  const selectedText = useCallback(() => {
    if (!selection) return "";
    const text = verses
      .filter((v) => v.number >= selection.start && v.number <= selection.end)
      .map((v) => v.text)
      .join(" ");
    const credit = `\n— ${label}${edition ? ` (${edition.abbreviation})` : ""}`;
    return `${text}${credit}${notice && edition?.online ? `\n${notice}` : ""}`;
  }, [verses, selection, label, edition, notice]);

  return {
    status,
    error: currentError,
    editions,
    edition,
    books,
    book,
    chapter: position.chapter,
    verses,
    selection,
    focusVerse: position.focusVerse,
    label,
    selectionRef,
    canStep: {
      previous: Boolean(book && stepChapter(books, position, -1)),
      next: Boolean(book && stepChapter(books, position, 1)),
    },
    setEdition: (id) => updatePrefs({ edition: id }),
    goTo,
    step,
    select,
    adjustEnd,
    clearSelection: () => readerStore.setState((p) => ({ ...p, selection: null })),
    selectedText,
    consumeFocus: () => readerStore.setState((p) => (p.focusVerse === null ? p : { ...p, focusVerse: null })),
    notice,
  };
}
