"use client";

import { useSyncExternalStore } from "react";

/** Must match the `wide` custom variant breakpoint in globals.css. */
export const WIDE_MEDIA_QUERY = "(min-width: 64rem)";

export type LayoutAttribute = "auto" | "desktop" | "mobile";

export function resolveWide(layout: string | undefined, mediaMatches: boolean): boolean {
  if (layout === "desktop") return true;
  if (layout === "mobile") return false;
  return mediaMatches;
}

function subscribe(onChange: () => void): () => void {
  const media = window.matchMedia(WIDE_MEDIA_QUERY);
  media.addEventListener("change", onChange);
  const observer = new MutationObserver(onChange);
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ["data-layout"] });
  return () => {
    media.removeEventListener("change", onChange);
    observer.disconnect();
  };
}

function getSnapshot(): boolean {
  return resolveWide(document.documentElement.dataset.layout, window.matchMedia(WIDE_MEDIA_QUERY).matches);
}

/**
 * Whether the desktop layout is in effect. Visual switching is done in CSS via
 * the `wide:` variant (correct before hydration); use this hook only where
 * semantics must follow the layout (e.g. tab roles), never for first paint.
 */
export function useWideLayout(): boolean {
  return useSyncExternalStore(subscribe, getSnapshot, () => false);
}
