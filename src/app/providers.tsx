"use client";

import { ThemeProvider } from "next-themes";
import type { ReactNode } from "react";
import { THEME_STORAGE_KEY } from "@/features/settings/models/preferences";
import { usePresentationShortcuts } from "@/features/presentation/viewmodels/usePresentationShortcuts";
import { useLyricFollowDriver } from "@/features/presentation/viewmodels/lyricFollow";
import { useOutputs, usePresentationSync } from "@/features/presentation/viewmodels/presentationStore";
import { useFollowAlongSync } from "@/features/presentation/viewmodels/followAlong";
import { usePreferencesSync } from "@/features/settings/viewmodels/preferencesStore";
import { useAudioSync } from "@/features/audio-listener/viewmodels/audioStore";
import { useRecognition, useRecognitionSync } from "@/features/recognition/viewmodels/recognitionStore";
import { useSuggestionShortcuts } from "@/features/recognition/viewmodels/useSuggestionShortcuts";

function PreferencesSync() {
  usePreferencesSync();
  return null;
}

/** Mirrors the native audio session and recognition engine (never starts them). */
function AudioSync() {
  useAudioSync();
  useRecognitionSync();
  const { runtime } = useRecognition();
  useSuggestionShortcuts(runtime === "desktop");
  return null;
}

/** Feeds the operator's program/output mirror and registers output shortcuts. */
function PresentationSync() {
  usePresentationSync();
  useFollowAlongSync();
  useLyricFollowDriver();
  const { runtime } = useOutputs();
  // The browser preview has no outputs, so no output shortcuts there.
  usePresentationShortcuts(runtime === "desktop");
  return null;
}

/**
 * Root providers for the operator window. Session, recognition and program
 * mirrors are module-level stores (see core/utils/createStore) and need no
 * provider; native event subscriptions are attached here, at a stable
 * lifecycle boundary that never remounts on navigation.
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
      <AudioSync />
      <PresentationSync />
      {children}
    </ThemeProvider>
  );
}
