import type { KeyboardEvent } from "react";

/**
 * Arrow/Home/End navigation for radio groups and tablists.
 * Returns the next index, or null if the key is not a navigation key.
 */
export function nextRovingIndex(
  event: KeyboardEvent,
  current: number,
  count: number,
  orientation: "horizontal" | "vertical" = "horizontal",
): number | null {
  const prevKeys = orientation === "horizontal" ? ["ArrowLeft", "ArrowUp"] : ["ArrowUp", "ArrowLeft"];
  const nextKeys = orientation === "horizontal" ? ["ArrowRight", "ArrowDown"] : ["ArrowDown", "ArrowRight"];
  if (prevKeys.includes(event.key)) return (current - 1 + count) % count;
  if (nextKeys.includes(event.key)) return (current + 1) % count;
  if (event.key === "Home") return 0;
  if (event.key === "End") return count - 1;
  return null;
}
