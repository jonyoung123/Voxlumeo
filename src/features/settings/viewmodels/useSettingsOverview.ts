"use client";

import { useMemo } from "react";
import { NAV_ITEMS } from "@/core/config/navigation";
import { BOOKMARKS_STORAGE_KEY } from "@/features/bookmarks/models/bookmarks";
import { OUTPUT_SHORTCUT_LIST } from "@/features/presentation/models/shortcuts";
import { SUGGESTION_SHORTCUT_LIST } from "@/features/recognition/models/shortcuts";
import { useProgramSummary } from "@/features/presentation/viewmodels/presentationStore";
import { useAudio } from "@/features/audio-listener/viewmodels/audioStore";
import { useRecognition } from "@/features/recognition/viewmodels/recognitionStore";
import { PREFERENCES_STORAGE_KEY, THEME_STORAGE_KEY } from "../models/preferences";
import { summarizeSettings, type CategorySummary } from "../models/settingsSummaries";
import type { SettingsCategoryId } from "../models/settingsCategories";
import { useAboutInfo, type AboutState } from "./useAboutInfo";
import { useAppearanceSettings } from "./useAppearanceSettings";
import { usePreferences } from "./preferencesStore";

/** Every key Voxlumeo writes to this window's local storage. Nothing else is stored there. */
export const STORED_KEYS = [PREFERENCES_STORAGE_KEY, THEME_STORAGE_KEY, BOOKMARKS_STORAGE_KEY] as const;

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
  const { outputs } = useProgramSummary();
  const { snapshot, devices } = useAudio();
  const { deviceId } = usePreferences().preferences.audio;
  const chosen = snapshot.device?.name ?? devices?.find((d) => d.id === deviceId)?.name ?? null;
  const audioState = snapshot.state;
  const { models } = useRecognition();
  const speechModel = models === null ? undefined : (models.find((m) => m.kind === "speech" && m.state === "installed")?.name ?? null);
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
        shortcutCount: NAV_ITEMS.length + OUTPUT_SHORTCUT_LIST.length + SUGGESTION_SHORTCUT_LIST.length,
        version: about.status === "ready" ? about.info.version : undefined,
        runtime,
        outputs,
        audio: { state: audioState, device: chosen },
        speechModel,
      }),
    [appearance.ready, appearance.theme, appearance.layout, appearance.textScale, storedBytes, about, runtime, outputs, audioState, chosen, speechModel],
  );

  return { summaries, storedBytes, runtime, about };
}
