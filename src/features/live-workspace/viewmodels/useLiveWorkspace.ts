"use client";

import { useCallback } from "react";
import { createStore, useStore } from "@/core/utils/createStore";
import { useWideLayout } from "@/core/viewport/useWideLayout";
import type { ContentType } from "@/features/recognition/models/contentType";

export const LIVE_REGIONS = ["input", "suggestions", "output"] as const;
export type LiveRegion = (typeof LIVE_REGIONS)[number];
export type SuggestionFilter = "all" | ContentType;

interface LiveWorkspaceUiState {
  /** Region shown in the compact (tabbed) layout. */
  activeRegion: LiveRegion;
  suggestionFilter: SuggestionFilter;
}

const INITIAL: LiveWorkspaceUiState = { activeRegion: "input", suggestionFilter: "all" };

/** UI-only state; kept at module scope so it survives route changes. Not persisted. */
const liveWorkspaceStore = createStore<LiveWorkspaceUiState>(INITIAL);

export function useLiveWorkspace() {
  const state = useStore(liveWorkspaceStore, () => INITIAL);
  const wide = useWideLayout();
  const setActiveRegion = useCallback((activeRegion: LiveRegion) => {
    liveWorkspaceStore.setState((prev) => ({ ...prev, activeRegion }));
  }, []);
  const setSuggestionFilter = useCallback((suggestionFilter: SuggestionFilter) => {
    liveWorkspaceStore.setState((prev) => ({ ...prev, suggestionFilter }));
  }, []);
  return { ...state, wide, setActiveRegion, setSuggestionFilter };
}
