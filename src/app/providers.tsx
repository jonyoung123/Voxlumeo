"use client";

import { ThemeProvider } from "next-themes";
import type { ReactNode } from "react";
import { THEME_STORAGE_KEY } from "@/features/settings/models/preferences";
import { usePreferencesSync } from "@/features/settings/viewmodels/preferencesStore";

function PreferencesSync() {
  usePreferencesSync();
  return null;
}

/**
 * Root providers for the operator window. Session, recognition and program
 * mirrors are module-level stores (see core/utils/createStore) and need no
 * provider; native event subscriptions will be attached here at a stable
 * lifecycle boundary in later phases.
 */
export function AppProviders({ children }: { children: ReactNode }) {
  return (
    <ThemeProvider
      attribute="class"
      storageKey={THEME_STORAGE_KEY}
      defaultTheme="system"
      enableSystem
      disableTransitionOnChange
    >
      <PreferencesSync />
      {children}
    </ThemeProvider>
  );
}
