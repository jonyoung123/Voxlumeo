"use client";

import { useCallback, useEffect } from "react";
import { createStore, useStore } from "@/core/utils/createStore";
import {
  BOOKMARK_LIMIT,
  BOOKMARKS_STORAGE_KEY,
  bookmarkId,
  parseBookmarks,
  serializeBookmarks,
  type Bookmark,
  type BookmarkTarget,
} from "../models/bookmarks";

const EMPTY: readonly Bookmark[] = [];
const store = createStore<readonly Bookmark[]>(EMPTY);
let loaded = false;

function storage(): Storage | null {
  try {
    return typeof window === "undefined" ? null : window.localStorage;
  } catch {
    return null;
  }
}

function load(): void {
  if (loaded) return;
  loaded = true;
  store.setState(parseBookmarks(storage()?.getItem(BOOKMARKS_STORAGE_KEY) ?? null));
}

function save(items: readonly Bookmark[]): void {
  store.setState(items);
  try {
    storage()?.setItem(BOOKMARKS_STORAGE_KEY, serializeBookmarks(items));
  } catch {
    // Storage full or blocked: keep the in-memory list for this session.
  }
}

export interface BookmarksViewModel {
  items: readonly Bookmark[];
  has: (target: BookmarkTarget) => boolean;
  toggle: (target: BookmarkTarget, label: string) => void;
  remove: (id: string) => void;
}

export function useBookmarks(kind?: BookmarkTarget["kind"]): BookmarksViewModel {
  useEffect(load, []);
  const all = useStore(store, () => EMPTY);
  const items = kind ? all.filter((b) => b.target.kind === kind) : all;
  const has = useCallback((target: BookmarkTarget) => all.some((b) => b.id === bookmarkId(target)), [all]);
  const toggle = useCallback((target: BookmarkTarget, label: string) => {
    const id = bookmarkId(target);
    const current = store.getState();
    if (current.some((b) => b.id === id)) save(current.filter((b) => b.id !== id));
    else if (current.length < BOOKMARK_LIMIT) save([...current, { id, label, target }]);
  }, []);
  const remove = useCallback((id: string) => save(store.getState().filter((b) => b.id !== id)), []);
  return { items, has, toggle, remove };
}

/** Test helper. */
export function resetBookmarksForTests(): void {
  loaded = false;
  store.setState(EMPTY);
}
