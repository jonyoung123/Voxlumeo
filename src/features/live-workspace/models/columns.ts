import { WORKSPACE_LIMITS, type WorkspacePreferences } from "@/features/settings/models/preferences";

export type SideColumn = "input" | "output";

/** Width of each drag handle between columns (rem). */
export const HANDLE_REM = 1;

const key = (column: SideColumn) => (column === "input" ? "inputWidth" : "outputWidth");

/**
 * Set one side column's width (rem), kept within its limits and, when the
 * available width is known, leaving Suggestions at least its minimum.
 */
export function resizeColumn(
  widths: WorkspacePreferences,
  column: SideColumn,
  width: number,
  availableRem: number | null,
): WorkspacePreferences {
  const limits = WORKSPACE_LIMITS[column];
  const other = column === "input" ? widths.outputWidth : widths.inputWidth;
  let max: number = limits.max;
  if (availableRem !== null) max = Math.min(max, availableRem - other - WORKSPACE_LIMITS.middleMin - 2 * HANDLE_REM);
  const value = Math.round(Math.max(limits.min, Math.min(width, max)) * 4) / 4;
  return { ...widths, [key(column)]: value };
}

export function columnWidth(widths: WorkspacePreferences, column: SideColumn): number {
  return widths[key(column)];
}
