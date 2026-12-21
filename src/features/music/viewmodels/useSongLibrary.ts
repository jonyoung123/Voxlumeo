"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AppError } from "@/core/errors/appError";
import { getRuntimeKind } from "@/core/tauri/runtime";
import { createStore, useStore } from "@/core/utils/createStore";
import { useImport } from "@/core/viewmodels/useImport";
import type { ContentRef } from "@/features/presentation/models/program";
import { arrangement, filterSongs, type Song, type SongHit, type SongSummary } from "../models/song";
import { songService } from "../services/songService";

/** Selected song for this session only (not persisted: no history). */
const selectedStore = createStore<string | null>(null);
export const openSong = (id: string) => selectedStore.setState(id);

type Load<T> = { state: "loading" } | { state: "ready"; value: T } | { state: "error"; message: string };

export function useSongLibrary() {
  const [songs, setSongs] = useState<Load<SongSummary[]>>({ state: "loading" });
  const [version, setVersion] = useState(0);
  const [notice, setNotice] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [linesPerBlock, setLinesPerBlock] = useState(2);
  const selectedId = useStore(selectedStore);
  const [loaded, setLoaded] = useState<{ id: string; load: Load<Song> } | null>(null);

  const reload = useCallback(() => setVersion((v) => v + 1), []);

  useEffect(() => {
    let cancelled = false;
    songService.list().then(
      (value) => !cancelled && setSongs({ state: "ready", value }),
      (error) => !cancelled && setSongs({ state: "error", message: AppError.from(error).message }),
    );
    return () => {
      cancelled = true;
    };
  }, [version]);

  useEffect(() => {
    songService.bundledNotice().then(setNotice, () => setNotice(null));
  }, []);

  useEffect(() => {
    if (!selectedId) return;
    let cancelled = false;
    songService.get(selectedId).then(
      (value) => !cancelled && setLoaded({ id: selectedId, load: { state: "ready", value } }),
      (error) => !cancelled && setLoaded({ id: selectedId, load: { state: "error", message: AppError.from(error).message } }),
    );
    return () => {
      cancelled = true;
    };
  }, [selectedId, version]);

  const song: Load<Song> | null = !selectedId ? null : loaded?.id === selectedId ? loaded.load : { state: "loading" };
  const visible = useMemo(() => filterSongs(songs.state === "ready" ? songs.value : [], filter), [songs, filter]);
  const current = song?.state === "ready" ? song.value : null;
  const sections = useMemo(() => (current ? arrangement(current) : []), [current]);
  const contentRef: ContentRef | null = current ? { kind: "song", songId: current.id, linesPerBlock } : null;

  const importer = useImport(
    songService.import,
    useCallback(
      (summary: SongSummary) => {
        reload();
        selectedStore.setState(summary.id);
        return `Imported “${summary.title}”.`;
      },
      [reload],
    ),
  );

  const remove = useCallback(
    async (id: string) => {
      try {
        await songService.remove(id);
        if (selectedStore.getState() === id) selectedStore.setState(null);
        reload();
        return null;
      } catch (error) {
        return AppError.from(error).message;
      }
    },
    [reload],
  );

  const adopt = useCallback(
    (summary: SongSummary) => {
      reload();
      selectedStore.setState(summary.id);
    },
    [reload],
  );

  return {
    desktop: getRuntimeKind() === "desktop",
    adopt,
    songs,
    visible,
    filter,
    setFilter,
    notice,
    selectedId,
    select: openSong,
    close: () => selectedStore.setState(null),
    song,
    sections,
    contentRef,
    linesPerBlock,
    setLinesPerBlock,
    importer,
    remove,
  };
}

export type SongLibraryViewModel = ReturnType<typeof useSongLibrary>;

/** Title and lyric phrase search (native, desktop only). */
export function useSongSearch() {
  const [query, setQuery] = useState("");
  const [state, setState] = useState<
    { state: "idle" } | { state: "loading" } | { state: "unavailable" } | { state: "done"; hits: SongHit[] } | { state: "error"; message: string }
  >({ state: "idle" });
  const request = useRef(0);

  const submit = useCallback(async () => {
    const text = query.trim();
    if (!text) return;
    if (getRuntimeKind() !== "desktop") return setState({ state: "unavailable" });
    const id = ++request.current;
    setState({ state: "loading" });
    try {
      const hits = await songService.search(text);
      if (id === request.current) setState({ state: "done", hits });
    } catch (error) {
      if (id === request.current) setState({ state: "error", message: AppError.from(error).message });
    }
  }, [query]);

  const clear = useCallback(() => {
    request.current += 1;
    setQuery("");
    setState({ state: "idle" });
  }, []);

  return { query, setQuery, result: state, submit, clear };
}
