import { useSyncExternalStore } from "react";

/**
 * Minimal application-level store (no external state library).
 *
 * Stores created with this helper live at module scope, outside any route
 * component, so their state survives client-side navigation. This is the
 * pattern for root-level view models (recognition focus, later the mirrors
 * of native session/program state). Keep stores feature-scoped and small —
 * never one global store.
 */
export interface Store<T> {
  getState(): T;
  setState(next: T | ((prev: T) => T)): void;
  subscribe(listener: () => void): () => void;
}

export function createStore<T>(initial: T): Store<T> {
  let state = initial;
  const listeners = new Set<() => void>();

  return {
    getState: () => state,
    setState(next) {
      const value = typeof next === "function" ? (next as (prev: T) => T)(state) : next;
      if (Object.is(value, state)) return;
      state = value;
      for (const listener of listeners) listener();
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

/**
 * Subscribe a component to a store. `getServerSnapshot` defaults to the
 * store's initial state so static export renders deterministic markup.
 */
export function useStore<T>(store: Store<T>, getServerSnapshot?: () => T): T {
  return useSyncExternalStore(
    store.subscribe,
    store.getState,
    getServerSnapshot ?? store.getState,
  );
}
