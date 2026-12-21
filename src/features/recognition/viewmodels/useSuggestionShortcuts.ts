"use client";

import { useShortcuts } from "@/core/keyboard/useShortcuts";
import { SUGGESTION_SHORTCUTS } from "../models/shortcuts";
import { suggestionActions, topSuggestion } from "./recognitionStore";

/** Operator-window suggestion shortcuts (suppressed while typing). */
export function useSuggestionShortcuts(enabled: boolean): void {
  useShortcuts(
    [
      {
        definition: SUGGESTION_SHORTCUTS.previewTop,
        run: () => {
          const top = topSuggestion();
          if (top) void suggestionActions.preview(top);
        },
      },
      {
        definition: SUGGESTION_SHORTCUTS.dismissTop,
        run: () => {
          const top = topSuggestion();
          if (top) void suggestionActions.dismiss(top);
        },
      },
    ],
    enabled,
  );
}
