"use client";

import { useTheme } from "next-themes";
import { useCallback, useSyncExternalStore } from "react";
import {
  DEFAULT_PREFERENCES,
  THEME_OPTIONS,
  type LayoutPreference,
  type MotionPreference,
  type TextScalePreference,
  type ThemePreference,
} from "../models/preferences";
import { updatePreferences, usePreferences } from "./preferencesStore";

const subscribeNoop = () => () => {};

function isThemePreference(value: string | undefined): value is ThemePreference {
  return !!value && (THEME_OPTIONS as readonly string[]).includes(value);
}

export function useAppearanceSettings() {
  const { theme, setTheme, resolvedTheme } = useTheme();
  const { preferences, hydrated } = usePreferences();
  // next-themes only knows the stored theme on the client.
  const mounted = useSyncExternalStore(subscribeNoop, () => true, () => false);

  const setLayout = useCallback((layout: LayoutPreference) => {
    updatePreferences((prev) => ({ ...prev, appearance: { ...prev.appearance, layout } }));
  }, []);
  const setTextScale = useCallback((textScale: TextScalePreference) => {
    updatePreferences((prev) => ({ ...prev, appearance: { ...prev.appearance, textScale } }));
  }, []);
  const setMotion = useCallback((motion: MotionPreference) => {
    updatePreferences((prev) => ({ ...prev, appearance: { ...prev.appearance, motion } }));
  }, []);

  /** Restore display defaults (theme, layout, text size, motion, reader settings). Onboarding state is untouched. */
  const resetAppearance = useCallback(() => {
    setTheme("system");
    updatePreferences((prev) => ({
      ...prev,
      appearance: { ...DEFAULT_PREFERENCES.appearance },
      reading: { ...DEFAULT_PREFERENCES.reading },
    }));
  }, [setTheme]);

  return {
    ready: mounted && hydrated,
    resetAppearance,
    theme: mounted && isThemePreference(theme) ? theme : "system",
    resolvedTheme: mounted ? resolvedTheme : undefined,
    setTheme: (value: ThemePreference) => setTheme(value),
    layout: preferences.appearance.layout,
    setLayout,
    textScale: preferences.appearance.textScale,
    setTextScale,
    motion: preferences.appearance.motion,
    setMotion,
  };
}
