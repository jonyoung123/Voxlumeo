"use client";

import { useEffect, useState } from "react";
import { getRuntimeKind } from "@/core/tauri/runtime";
import { bibleData } from "@/features/bible-reader/services/bibleData";
import type { Edition } from "@/features/bible-reader/models/bible";
import { bookService } from "@/features/books/services/bookService";
import { songService } from "@/features/music/services/songService";
import { getLibraryUsage, type LibraryUsage } from "../services/libraryUsage";

export interface LibraryOverview {
  editions: Edition[] | null;
  songs: { bundled: number; imported: number } | null;
  books: { bundled: number; imported: number } | null;
  usage: LibraryUsage | null;
}

const count = (items: { source: string }[]) => ({
  bundled: items.filter((i) => i.source === "bundled").length,
  imported: items.filter((i) => i.source === "imported").length,
});

/** What content is available on this device (read-only overview for Settings). */
export function useLibraryOverview(): LibraryOverview {
  const [overview, setOverview] = useState<LibraryOverview>({ editions: null, songs: null, books: null, usage: null });

  useEffect(() => {
    let cancelled = false;
    const patch = (p: Partial<LibraryOverview>) => !cancelled && setOverview((o) => ({ ...o, ...p }));
    bibleData.editions().then((editions) => patch({ editions }), () => {});
    songService.list().then((s) => patch({ songs: count(s) }), () => {});
    bookService.list().then((b) => patch({ books: count(b) }), () => {});
    if (getRuntimeKind() === "desktop") getLibraryUsage().then((usage) => patch({ usage }), () => {});
    return () => {
      cancelled = true;
    };
  }, []);

  return overview;
}
