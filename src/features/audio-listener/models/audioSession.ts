/**
 * Audio session contract (frontend mirror). The native AudioSessionManager
 * (Phase 4) is the single owner of capture; the UI only renders snapshots.
 *
 * Lifecycle: idle → starting → listening ⇄ paused → stopping → idle,
 * with recoverable `error` / `degraded`.
 */
export type AudioSessionStatus = "idle" | "starting" | "listening" | "paused" | "stopping" | "degraded" | "error";

export type CaptureUnavailableReason =
  /** Native capture service has not been built yet. */
  | "not_implemented"
  /** Running in a browser preview without the desktop runtime. */
  | "browser_preview"
  | "permission_denied"
  | "no_input_device";

export interface AudioSessionSnapshot {
  status: AudioSessionStatus;
  sessionId: string | null;
  /** Monotonic elapsed time in milliseconds for the current session. */
  elapsedMs: number;
  deviceName: string | null;
  capture: { available: true } | { available: false; reason: CaptureUnavailableReason };
}

/** Startup state: always stopped (never listen on launch). */
export const INITIAL_AUDIO_SESSION: AudioSessionSnapshot = Object.freeze({
  status: "idle",
  sessionId: null,
  elapsedMs: 0,
  deviceName: null,
  capture: { available: false, reason: "not_implemented" },
}) as AudioSessionSnapshot;

export function isCapturing(status: AudioSessionStatus): boolean {
  return status === "listening" || status === "paused" || status === "starting" || status === "degraded";
}

export function formatElapsed(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return [h, m, s].map((n) => String(n).padStart(2, "0")).join(":");
}
