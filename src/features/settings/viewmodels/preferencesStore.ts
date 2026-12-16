"use client";

import { useEffect } from "react";
import { createStore, useStore } from "@/core/utils/createStore";
import { DEFAULT_PREFERENCES, type Preferences } from "../models/preferences";
import { applyAppearanceToDocument } from "../services/appearanceDom";
import {
  createLocalPreferencesRepository,
  type PreferencesRepository,
} from "../services/preferencesRepository";

interface PreferencesState {
  /** False until persisted preferences have been read on the client. */
  hydrated: boolean;
  preferences: Preferences;
}

const SERVER_SNAPSHOT: PreferencesState = { hydrated: false, preferences: DEFAULT_PREFERENCES };

export const preferencesStore = createStore<PreferencesState>(SERVER_SNAPSHOT);

let repository: PreferencesRepository | null = null;

/** Mount once at the root. Loads, applies and persists preferences. */
export function usePreferencesSync(repo?: PreferencesRepository): void {
  useEffect(() => {
    repository = repo ?? createLocalPreferencesRepository();
    const loaded = repository.load();
    preferencesStore.setState({ hydrated: true, preferences: loaded });
    applyAppearanceToDocument(loaded.appearance);
    return () => {
      repository = null;
    };
  }, [repo]);
}

export function updatePreferences(update: (prev: Preferences) => Preferences): void {
  const prev = preferencesStore.getState();
  const next = update(prev.preferences);
  preferencesStore.setState({ ...prev, preferences: next });
  applyAppearanceToDocument(next.appearance);
  repository?.save(next);
}

export function usePreferences(): PreferencesState {
  return useStore(preferencesStore, () => SERVER_SNAPSHOT);
}
