import { useCallback, useSyncExternalStore } from "react";
import type { Store } from "./createStore";

/**
 * Subscribe to a primitive derived from a store: the component re-renders
 * only when the selected value changes (e.g. whole seconds of a 15 Hz clock).
 * The selector must return a primitive or a stable reference.
 */
export function useStoreSelector<T, U>(store: Store<T>, select: (state: T) => U, serverValue: U): U {
  const get = useCallback(() => select(store.getState()), [store, select]);
  return useSyncExternalStore(store.subscribe, get, () => serverValue);
}
