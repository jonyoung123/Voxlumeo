"use client";

import { useCallback, useRef, useState, type RefObject } from "react";
import { WORKSPACE_LIMITS, type WorkspacePreferences } from "@/features/settings/models/preferences";
import { updatePreferences, usePreferences } from "@/features/settings/viewmodels/preferencesStore";
import { columnWidth, resizeColumn, type SideColumn } from "../models/columns";

function availableRem(container: HTMLElement | null): number | null {
  if (!container) return null;
  const px = container.getBoundingClientRect().width;
  const rem = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
  return px > 0 ? px / rem : null;
}

/**
 * Live Workspace column widths. Dragging updates a draft (no saving on every
 * pixel); letting go saves it with the other display preferences.
 */
export function useWorkspaceColumns(container: RefObject<HTMLElement | null>) {
  const saved = usePreferences().preferences.workspace;
  const [draft, setDraft] = useState<WorkspacePreferences | null>(null);
  // Mirrors `draft` for the commit callback (never read during render).
  const pending = useRef<WorkspacePreferences | null>(null);
  const widths = draft ?? saved;

  const resize = useCallback(
    (column: SideColumn, width: number) => {
      const next = resizeColumn(pending.current ?? saved, column, width, availableRem(container.current));
      pending.current = next;
      setDraft(next);
    },
    [container, saved],
  );
  const commit = useCallback(() => {
    const next = pending.current;
    pending.current = null;
    setDraft(null);
    if (next) updatePreferences((prev) => ({ ...prev, workspace: next }));
  }, []);
  const reset = useCallback((column: SideColumn) => {
    pending.current = null;
    setDraft(null);
    updatePreferences((prev) => ({
      ...prev,
      workspace: { ...prev.workspace, [column === "input" ? "inputWidth" : "outputWidth"]: WORKSPACE_LIMITS[column].default },
    }));
  }, []);

  return {
    widths,
    width: (column: SideColumn) => columnWidth(widths, column),
    resize,
    commit,
    reset,
  };
}
