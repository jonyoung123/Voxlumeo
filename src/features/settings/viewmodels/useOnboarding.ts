"use client";

import { useCallback } from "react";
import { updatePreferences, usePreferences } from "./preferencesStore";

export function useOnboarding() {
  const { preferences, hydrated } = usePreferences();
  const dismiss = useCallback(() => {
    updatePreferences((prev) => ({ ...prev, onboarding: { ...prev.onboarding, welcomeDismissed: true } }));
  }, []);
  const reset = useCallback(() => {
    updatePreferences((prev) => ({ ...prev, onboarding: { ...prev.onboarding, welcomeDismissed: false } }));
  }, []);
  return {
    /** Only show once storage has been read, so it never flashes for returning users. */
    showWelcome: hydrated && !preferences.onboarding.welcomeDismissed,
    dismiss,
    reset,
  };
}
