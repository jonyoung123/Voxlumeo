"use client";

import { useCallback } from "react";
import { createStore, useStore } from "@/core/utils/createStore";
import {
  AUTO_FOCUS,
  onlyFocus,
  toggleFocusType,
  type ContentType,
  type RecognitionFocus,
} from "../models/contentType";

/**
 * Global recognition focus. Lives outside route components so navigating to
 * Music/Bible/Books never silently changes it; it only changes through these
 * explicit actions. `useRecognitionSync` forwards changes to `set_recognition_focus`.
 */
export const recognitionFocusStore = createStore<RecognitionFocus>(AUTO_FOCUS);

export function useRecognitionFocus() {
  const focus = useStore(recognitionFocusStore, () => AUTO_FOCUS);
  const toggle = useCallback((type: ContentType) => {
    recognitionFocusStore.setState((prev) => toggleFocusType(prev, type));
  }, []);
  const setAuto = useCallback(() => recognitionFocusStore.setState(AUTO_FOCUS), []);
  const setOnly = useCallback((type: ContentType) => recognitionFocusStore.setState(onlyFocus(type)), []);
  return { focus, toggle, setAuto, setOnly };
}
