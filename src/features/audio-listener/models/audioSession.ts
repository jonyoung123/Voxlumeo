import { z } from "zod";

/**
 * Audio session contract (mirror of src-tauri/src/audio). The native owner
 * thread is the single owner of capture; the UI renders snapshots and level
 * events and sends explicit operator commands.
 *
 * Lifecycle: idle → starting → listening ⇄ paused → stopping → idle.
 * `interrupted`: the input was lost (unplugged, sleep); capture is released,
 * the session is kept, and Resume or switching input continues it.
 */
export const sessionStateSchema = z.enum(["idle", "starting", "listening", "paused", "interrupted", "stopping"]);
export type AudioSessionStatus = z.infer<typeof sessionStateSchema>;

export const audioDeviceSchema = z.object({ id: z.string(), name: z.string(), isDefault: z.boolean() });
export type AudioDevice = z.infer<typeof audioDeviceSchema>;

export const permissionSchema = z.enum(["granted", "notDetermined", "denied", "unknown"]);
export type MicPermission = z.infer<typeof permissionSchema>;

export const audioIssueSchema = z.object({ code: z.string(), message: z.string() });
export type AudioIssue = z.infer<typeof audioIssueSchema>;

export const audioSnapshotSchema = z.object({
  state: sessionStateSchema,
  sessionId: z.string().nullable(),
  device: audioDeviceSchema.nullable(),
  elapsedMs: z.number().nonnegative(),
  inputRate: z.number().int().nullable(),
  channels: z.number().int().nullable(),
  gain: z.number(),
  permission: permissionSchema,
  issue: audioIssueSchema.nullable(),
});
export type AudioSnapshot = z.infer<typeof audioSnapshotSchema>;

export const levelUpdateSchema = z.object({
  sessionId: z.string(),
  rmsDb: z.number(),
  peakDb: z.number(),
  level: z.number().int().min(0).max(100),
  active: z.boolean(),
  clipping: z.boolean(),
  elapsedMs: z.number().nonnegative(),
});
export type LevelUpdate = z.infer<typeof levelUpdateSchema>;


/** Startup state: always stopped (never listen on launch). */
export const INITIAL_AUDIO_SNAPSHOT: AudioSnapshot = Object.freeze({
  state: "idle",
  sessionId: null,
  device: null,
  elapsedMs: 0,
  inputRate: null,
  channels: null,
  gain: 1,
  permission: "unknown",
  issue: null,
}) as AudioSnapshot;

export function isCapturing(status: AudioSessionStatus): boolean {
  return status === "listening" || status === "paused" || status === "starting";
}

/** A session exists (it may be paused or interrupted). */
export function hasSession(status: AudioSessionStatus): boolean {
  return status !== "idle" && status !== "stopping";
}

export function formatElapsed(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return [h, m, s].map((n) => String(n).padStart(2, "0")).join(":");
}

/** Plain-language level description (the meter is never the only cue). */
export function describeLevel(level: LevelUpdate | null, status: AudioSessionStatus): string {
  if (status === "paused") return "Paused: nothing is being captured.";
  if (status === "interrupted") return "Input lost: nothing is being captured.";
  if (status !== "listening" || !level) return "Not listening.";
  if (level.clipping) return "Too loud: the input is clipping. Lower the gain or the desk send.";
  if (level.rmsDb < -55) return "Very quiet: check the input is connected and unmuted.";
  if (level.rmsDb < -40) return level.active ? "Quiet signal, voice detected." : "Quiet signal.";
  return level.active ? "Good level, voice detected." : "Good level.";
}
