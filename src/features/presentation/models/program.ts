/**
 * Operator-side summary of the authoritative ProgramState (owned natively from
 * Phase 3). Only approved content ever reaches program; on launch it is blank
 * and is never restored from disk.
 */
export type ProgramVisibility = "blank" | "visible";

export type OverlayServiceStatus = "stopped" | "starting" | "running" | "error";
export type ProjectorStatus = "closed" | "open" | "disconnected";

export interface ProgramSummary {
  /** Monotonic revision; outputs reject anything older than what they hold. */
  revision: number;
  visibility: ProgramVisibility;
  locked: boolean;
  /** Short operator-facing label of what is on air, e.g. "John 1:1 (KJV)". */
  label: string | null;
  outputs: {
    overlay: OverlayServiceStatus;
    overlayClients: number;
    projector: ProjectorStatus;
  };
}

export const INITIAL_PROGRAM: ProgramSummary = Object.freeze({
  revision: 0,
  visibility: "blank",
  locked: false,
  label: null,
  outputs: { overlay: "stopped", overlayClients: 0, projector: "closed" },
}) as ProgramSummary;
