"use client";

import { createStore, useStore } from "@/core/utils/createStore";
import { INITIAL_AUDIO_SESSION, type AudioSessionSnapshot } from "../models/audioSession";

/**
 * Root-level mirror of the native audio session. Phase 4 replaces the static
 * initial value with snapshots + `audio:status` events from the native
 * AudioSessionManager. Until then capture is reported as unavailable — the UI
 * never simulates listening.
 */
export const audioSessionStore = createStore<AudioSessionSnapshot>(INITIAL_AUDIO_SESSION);

export function useAudioSession(): AudioSessionSnapshot {
  return useStore(audioSessionStore, () => INITIAL_AUDIO_SESSION);
}
