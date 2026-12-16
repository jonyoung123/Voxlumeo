"use client";

import { useCallback, useSyncExternalStore } from "react";
import { readHashValue } from "./hash";

/**
 * Selection stored in the URL hash (`/settings#privacy`, `/guide#obs-overlay`):
 * deep-linkable, works with static export, and Back returns to the list on
 * compact layouts.
 *
 * `window.history.pushState` is used (Next.js integrates native pushState with
 * its router state). It does not fire `hashchange`, so listeners are notified
 * directly; back/forward arrive as `popstate`.
 */
const listeners = new Set<() => void>();

function notify() {
  listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  window.addEventListener("hashchange", listener);
  window.addEventListener("popstate", listener);
  return () => {
    listeners.delete(listener);
    window.removeEventListener("hashchange", listener);
    window.removeEventListener("popstate", listener);
  };
}

export function selectHash(value: string | null): void {
  if ((readHashValue(window.location.hash) || null) === value) return;
  const url = `${window.location.pathname}${window.location.search}${value ? `#${value}` : ""}`;
  window.history.pushState(window.history.state, "", url);
  notify();
}

/** Current hash value narrowed by `parse`, or null when absent/unknown. */
export function useHashSelection<T extends string>(
  parse: (hash: string) => T | null,
): { selected: T | null; select: (value: T | null) => void } {
  const selected = useSyncExternalStore(
    subscribe,
    () => parse(window.location.hash),
    () => null,
  );
  const select = useCallback((value: T | null) => selectHash(value), []);
  return { selected, select };
}
