"use client";

import { selectHash, useHashSelection } from "@/core/utils/useHashSelection";
import { parseSettingsHash, type SettingsCategoryId } from "../models/settingsCategories";

export function selectSettingsCategory(id: SettingsCategoryId | null): void {
  selectHash(id);
}

/** Explicitly selected Settings category from the URL hash, or null (list / default). */
export function useSettingsCategory() {
  return useHashSelection<SettingsCategoryId>(parseSettingsHash);
}
