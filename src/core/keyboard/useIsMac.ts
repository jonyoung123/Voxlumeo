"use client";

import { useSyncExternalStore } from "react";
import { isMacPlatform } from "./shortcuts";

const subscribeNoop = () => () => {};

/**
 * Platform for shortcut labels. Static HTML is rendered with non-Mac labels;
 * the client switches after hydration, avoiding a hydration mismatch.
 */
export function useIsMac(): boolean {
  return useSyncExternalStore(subscribeNoop, isMacPlatform, () => false);
}
