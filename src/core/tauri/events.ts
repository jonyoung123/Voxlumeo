import { listen } from "@tauri-apps/api/event";
import type { z } from "zod";
import { getRuntimeKind } from "./runtime";

/**
 * Subscribe to a native event with a validated payload. Invalid payloads are
 * dropped (never half-applied). In the browser preview there are no native
 * events and this resolves to a no-op unsubscribe.
 *
 * Call from a stable lifecycle boundary (a root-level sync hook) and always
 * call the returned function on unmount.
 */
export function listenEvent<S extends z.ZodType>(
  event: string,
  schema: S,
  handler: (payload: z.infer<S>) => void,
): () => void {
  if (getRuntimeKind() !== "desktop") return () => {};
  let disposed = false;
  let unlisten: (() => void) | null = null;
  listen(event, (message) => {
    const parsed = schema.safeParse(message.payload);
    if (parsed.success && !disposed) handler(parsed.data);
  })
    .then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    })
    .catch(() => {
      // Listening is best-effort; snapshots on mount keep state correct.
    });
  return () => {
    disposed = true;
    unlisten?.();
  };
}
