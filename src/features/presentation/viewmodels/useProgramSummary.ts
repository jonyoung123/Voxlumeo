"use client";

import { createStore, useStore } from "@/core/utils/createStore";
import { INITIAL_PROGRAM, type ProgramSummary } from "../models/program";

/**
 * Root-level mirror of program/output state. Phase 3 feeds it from the native
 * ProgramState via `presentation:program-updated` events + snapshots.
 */
export const programSummaryStore = createStore<ProgramSummary>(INITIAL_PROGRAM);

export function useProgramSummary(): ProgramSummary {
  return useStore(programSummaryStore, () => INITIAL_PROGRAM);
}
