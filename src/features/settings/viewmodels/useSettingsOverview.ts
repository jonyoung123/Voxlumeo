"use client";

import { useMemo } from "react";
import { NAV_ITEMS } from "@/core/config/navigation";
import { PREFERENCES_STORAGE_KEY, THEME_STORAGE_KEY } from "../models/preferences";
import { summarizeSettings, type CategorySummary } from "../models/settingsSummaries";
import type { SettingsCategoryId } from "../models/settingsCategories";
import { useAboutInfo, type AboutState } from "./useAboutInfo";
import { useAppearanceSettings } from "./useAppearanceSettings";

/** Every key Voxlumeo writes to this window's local storage. Nothing else is stored there. */
export const STORED_KEYS = [PREFERENCES_STORAGE_KEY, THEME_STORAGE_KEY] as const;

/** UTF-16 size of Voxlumeo's local-storage entries (what the browser actually keeps). */
export function measureStoredBytes(storage: Pick<Storage, "getItem"> | null): number | null {
  if (!storage) return null;
  try {
    return STORED_KEYS.reduce((sum, key) => {
      const value = storage.getItem(key);
      return value === null ? sum : sum + (key.length + value.length) * 2;
    }, 0);
  } catch {
    return null;
  }
}

export interface SettingsOverview {
  summaries: Record<SettingsCategoryId, CategorySummary>;
  storedBytes: number | null;
  runtime: ReturnType<typeof useAboutInfo>["runtime"];
  about: AboutState;
}

export function useSettingsOverview(): SettingsOverview {
  const appearance = useAppearanceSettings();
  const { runtime, about } = useAboutInfo();
  // Two small getItem calls; this hook re-renders whenever theme or preferences change,
  // so the figure stays current. Local storage is only readable once hydrated.
  const storedBytes = appearance.ready ? measureStoredBytes(window.localStorage) : null;

  const summaries = useMemo(
    () =>
      summarizeSettings({
        theme: appearance.ready ? appearance.theme : undefined,
        layout: appearance.layout,
        textScale: appearance.textScale,
        storedBytes,
        shortcutCount: NAV_ITEMS.length,
        version: about.status === "ready" ? about.info.version : undefined,
        runtime,
      }),
    [appearance.ready, appearance.theme, appearance.layout, appearance.textScale, storedBytes, about, runtime],
  );

  return { summaries, storedBytes, runtime, about };
}
