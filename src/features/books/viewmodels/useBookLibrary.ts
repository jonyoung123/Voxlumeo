"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { AppError } from "@/core/errors/appError";
import { getRuntimeKind } from "@/core/tauri/runtime";
import { createStore, useStore } from "@/core/utils/createStore";
import { useImport } from "@/core/viewmodels/useImport";
import type { ContentRef } from "@/features/presentation/models/program";
import {
  formatPassage,
  selectParagraph,
  type BookChapterView,
  type BookHit,
  type BookMeta,
  type ParagraphSelection,
} from "../models/book";
import { bookService } from "../services/bookService";

/** Open book position for this session only (never persisted: no history). */
interface ReaderPosition {
  bookId: string | null;
  chapter: number;
  selection: ParagraphSelection | null;
  focus: number | null;
}
const positionStore = createStore<ReaderPosition>({ bookId: null, chapter: 0, selection: null, focus: null });

export function openBook(bookId: string, chapter = 0, paragraph: number | null = null): void {
  positionStore.setState({
    bookId,
    chapter,
    selection: paragraph === null ? null : { start: paragraph, end: paragraph },
    focus: paragraph,
  });
}

type Load<T> = { state: "loading" } | { state: "ready"; value: T } | { state: "error"; message: string };

export function useBookLibrary() {
  const [books, setBooks] = useState<Load<BookMeta[]>>({ state: "loading" });
  const [version, setVersion] = useState(0);
  const position = useStore(positionStore);
  const [loaded, setLoaded] = useState<{ key: string; load: Load<BookChapterView> } | null>(null);
  const reload = useCallback(() => setVersion((v) => v + 1), []);

  useEffect(() => {
    let cancelled = false;
    bookService.list().then(
      (value) => !cancelled && setBooks({ state: "ready", value }),
      (error) => !cancelled && setBooks({ state: "error", message: AppError.from(error).message }),
    );
    return () => {
      cancelled = true;
    };
  }, [version]);

  const { bookId, chapter } = position;
  const key = bookId ? `${bookId}#${chapter}` : null;
  useEffect(() => {
    if (!bookId) return;
    const k = `${bookId}#${chapter}`;
    let cancelled = false;
    bookService.chapter(bookId, chapter).then(
      (value) => !cancelled && setLoaded({ key: k, load: { state: "ready", value } }),
      (error) => !cancelled && setLoaded({ key: k, load: { state: "error", message: AppError.from(error).message } }),
    );
    return () => {
      cancelled = true;
    };
  }, [bookId, chapter, version]);

  const view: Load<BookChapterView> | null = !key ? null : loaded?.key === key ? loaded.load : { state: "loading" };
  const current = view?.state === "ready" ? view.value : null;
  const { selection } = position;
  const label = current && selection ? formatPassage(current.title, selection) : "";
  const contentRef: ContentRef | null =
    current && selection
      ? { kind: "book", bookId: current.book.id, chapter: current.chapter, paragraphStart: selection.start, paragraphEnd: selection.end }
      : null;

  const goToChapter = useCallback((chapter: number) => {
    positionStore.setState((p) => ({ ...p, chapter, selection: null, focus: null }));
  }, []);

  const importer = useImport(
    bookService.import,
    useCallback(
      (meta: BookMeta) => {
        reload();
        openBook(meta.id);
        return `Imported “${meta.title}” (${meta.chapterCount} chapters, ${meta.paragraphCount} paragraphs).`;
      },
      [reload],
    ),
  );

  const remove = useCallback(
    async (id: string) => {
      try {
        await bookService.remove(id);
        if (positionStore.getState().bookId === id) positionStore.setState({ bookId: null, chapter: 0, selection: null, focus: null });
        reload();
        return null;
      } catch (error) {
        return AppError.from(error).message;
      }
    },
    [reload],
  );

  return {
    desktop: getRuntimeKind() === "desktop",
    books,
    bookId: position.bookId,
    view,
    current,
    selection,
    focus: position.focus,
    label,
    contentRef,
    open: openBook,
    close: () => positionStore.setState({ bookId: null, chapter: 0, selection: null, focus: null }),
    goToChapter,
    select: (index: number, extend: boolean) =>
      positionStore.setState((p) => ({ ...p, selection: selectParagraph(p.selection, index, extend), focus: null })),
    clearSelection: () => positionStore.setState((p) => ({ ...p, selection: null })),
    consumeFocus: () => positionStore.setState((p) => (p.focus === null ? p : { ...p, focus: null })),
    selectedText: () =>
      current && selection
        ? `${current.paragraphs.slice(selection.start, selection.end + 1).join("\n\n")}\n— ${current.book.title}, ${current.book.author}`
        : "",
    importer,
    remove,
  };
}

export type BookLibraryViewModel = ReturnType<typeof useBookLibrary>;

/** Passage search across all books, or within the open one (native, desktop only). */
export function useBookSearch() {
  const [query, setQuery] = useState("");
  const [state, setState] = useState<
    { state: "idle" } | { state: "loading" } | { state: "unavailable" } | { state: "done"; hits: BookHit[] } | { state: "error"; message: string }
  >({ state: "idle" });
  const request = useRef(0);

  const submit = useCallback(
    async (bookId: string | null) => {
      const text = query.trim();
      if (!text) return;
      if (getRuntimeKind() !== "desktop") return setState({ state: "unavailable" });
      const id = ++request.current;
      setState({ state: "loading" });
      try {
        const hits = await bookService.search(text, bookId);
        if (id === request.current) setState({ state: "done", hits });
      } catch (error) {
        if (id === request.current) setState({ state: "error", message: AppError.from(error).message });
      }
    },
    [query],
  );

  const clear = useCallback(() => {
    request.current += 1;
    setQuery("");
    setState({ state: "idle" });
  }, []);

  return { query, setQuery, result: state, submit, clear };
}
