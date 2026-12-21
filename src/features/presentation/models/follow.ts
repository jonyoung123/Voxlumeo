import { z } from "zod";
import type { ProgramSnapshot } from "./program";

/**
 * Follow along (native follow mode): while a song or Scripture passage is
 * live, Voxlumeo moves the output to the line or verse it hears being sung
 * or read. Off until the operator turns it on; any change the operator makes
 * to the output holds it off for a few seconds.
 */
/** Follow along moved the output (sent just before the program update). */
export const followMovedSchema = z.object({
  revision: z.number().int().nonnegative(),
  blockIndex: z.number().int().nonnegative(),
  /** Estimated playback position of a timed song, when it has timing. */
  positionMs: z.number().int().nonnegative().nullable(),
});
export type FollowMoved = z.infer<typeof followMovedSchema>;

export const followStatusSchema = z.object({
  enabled: z.boolean(),
  /** Set while the operator's own change holds follow mode off. */
  resumesInMs: z.number().int().nonnegative().nullable(),
});
export type FollowStatus = z.infer<typeof followStatusSchema>;

/** Matches the native hold after an operator change. */
export const FOLLOW_RESUME_MS = 5_000;

export type FollowView =
  | { state: "off" }
  | { state: "following" }
  | { state: "timing" }
  | { state: "yourTurn"; seconds: number }
  | { state: "paused"; reason: string };

/** What the operator should see, from the native status and the program. */
export function followView(
  status: FollowStatus | null,
  program: ProgramSnapshot | null,
  listening: boolean,
  resumesInMs: number | null,
  timing = false,
): FollowView {
  if (!status?.enabled) return { state: "off" };
  const content = program?.content;
  if (!content) return { state: "paused", reason: "Waiting for a song or passage to go live." };
  if (content.kind === "book") return { state: "paused", reason: "Book passages are moved by hand." };
  if (!program.visible) return { state: "paused", reason: "Paused while the output is blank." };
  if (program.locked) return { state: "paused", reason: "Paused while the output is locked." };
  if (!listening) return { state: "paused", reason: "Start listening so Voxlumeo can hear where you are." };
  if (resumesInMs !== null && resumesInMs > 0) return { state: "yourTurn", seconds: Math.ceil(resumesInMs / 1000) };
  if (timing) return { state: "timing" };
  return { state: "following" };
}
