import { isTauri } from "@tauri-apps/api/core";

export type RuntimeKind = "desktop" | "browser";

/**
 * Where the UI is running. `browser` means `next dev` or a static preview
 * without native services: anything native must show an explicit
 * "unavailable in browser preview" state, never a silent mock.
 */
export function getRuntimeKind(): RuntimeKind {
  if (typeof window === "undefined") return "browser";
  return isTauri() ? "desktop" : "browser";
}
