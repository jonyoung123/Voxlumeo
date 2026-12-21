"use client";

import { useCallback } from "react";
import type { ReadingPreferences } from "../models/preferences";
import { updatePreferences, usePreferences } from "./preferencesStore";

/** Reader display settings (shared by Bible, Music and Books readers). */
export function useReadingPreferences(): [ReadingPreferences, (patch: Partial<ReadingPreferences>) => void] {
  const { preferences } = usePreferences();
  const update = useCallback((patch: Partial<ReadingPreferences>) => {
    updatePreferences((prev) => ({ ...prev, reading: { ...prev.reading, ...patch } }));
  }, []);
  return [preferences.reading, update];
}
