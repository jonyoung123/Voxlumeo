"use client";

import { useShortcuts } from "@/core/keyboard/useShortcuts";
import { OUTPUT_SHORTCUTS } from "../models/shortcuts";
import {
  navigateProgram,
  stepPreview,
  takePreviewLive,
  toggleBlank,
  toggleLock,
} from "./presentationStore";

/** Window-level output shortcuts for the operator window. Enable only where native outputs exist. */
export function usePresentationShortcuts(enabled: boolean): void {
  useShortcuts(
    [
      { definition: OUTPUT_SHORTCUTS.takeLive, run: () => void takePreviewLive() },
      { definition: OUTPUT_SHORTCUTS.programNext, run: () => void navigateProgram({ direction: "next" }) },
      { definition: OUTPUT_SHORTCUTS.programPrevious, run: () => void navigateProgram({ direction: "previous" }) },
      { definition: OUTPUT_SHORTCUTS.blank, run: () => void toggleBlank() },
      { definition: OUTPUT_SHORTCUTS.lock, run: () => void toggleLock() },
      { definition: OUTPUT_SHORTCUTS.previewNext, run: () => stepPreview(1) },
      { definition: OUTPUT_SHORTCUTS.previewPrevious, run: () => stepPreview(-1) },
    ],
    enabled,
  );
}
