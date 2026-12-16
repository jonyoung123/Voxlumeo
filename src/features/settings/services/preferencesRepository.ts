import {
  PREFERENCES_STORAGE_KEY,
  parsePreferences,
  preferencesSchema,
  type Preferences,
} from "../models/preferences";

/** Storage contract so view models can be tested without real storage. */
export interface PreferencesRepository {
  load(): Preferences;
  save(preferences: Preferences): void;
}

export function createLocalPreferencesRepository(
  storage: Pick<Storage, "getItem" | "setItem"> | null = typeof window === "undefined"
    ? null
    : window.localStorage,
): PreferencesRepository {
  return {
    load() {
      if (!storage) return parsePreferences(null);
      try {
        return parsePreferences(storage.getItem(PREFERENCES_STORAGE_KEY));
      } catch {
        return parsePreferences(null);
      }
    },
    save(preferences) {
      if (!storage) return;
      const valid = preferencesSchema.parse(preferences);
      try {
        storage.setItem(PREFERENCES_STORAGE_KEY, JSON.stringify(valid));
      } catch {
        // Storage full or unavailable: keep the in-memory value; nothing else to do.
      }
    },
  };
}
