"use client";

import { useEffect } from "react";
import { AppError } from "@/core/errors/appError";
import { listenEvent } from "@/core/tauri/events";
import { getRuntimeKind } from "@/core/tauri/runtime";
import { createStore, useStore } from "@/core/utils/createStore";
import { useStoreSelector } from "@/core/utils/useStoreSelector";
import { preferencesStore, updatePreferences } from "@/features/settings/viewmodels/preferencesStore";
import {
  INITIAL_AUDIO_SNAPSHOT,
  audioSnapshotSchema,
  levelUpdateSchema,
  type AudioDevice,
  type AudioSnapshot,
  type LevelUpdate,
} from "../models/audioSession";
import { AUDIO_EVENTS, audioService as service } from "../services/audioService";

/**
 * Root-level mirror of the single native audio session. Lives outside route
 * components so navigating never stops, restarts or duplicates capture.
 * Nothing here is persisted except the chosen input and gain (preferences).
 */
export interface AudioState {
  runtime: "unknown" | "browser" | "desktop";
  snapshot: AudioSnapshot;
  devices: AudioDevice[] | null;
  /** A start/stop/pause request is in flight. */
  busy: boolean;
  /** Last command error, shown next to the controls. */
  error: string | null;
}

const INITIAL: AudioState = { runtime: "unknown", snapshot: INITIAL_AUDIO_SNAPSHOT, devices: null, busy: false, error: null };
export const audioStore = createStore<AudioState>(INITIAL);
/** Level updates are separate so 15 Hz meters don't re-render the shell. */
export const levelStore = createStore<LevelUpdate | null>(null);

export function useAudio(): AudioState {
  return useStore(audioStore, () => INITIAL);
}

export function useAudioLevel(): LevelUpdate | null {
  return useStore(levelStore, () => null);
}

const elapsedSeconds = (level: LevelUpdate | null) => {
  const { snapshot } = audioStore.getState();
  const ms = snapshot.state === "listening" && level?.sessionId === snapshot.sessionId ? level.elapsedMs : snapshot.elapsedMs;
  return Math.floor(ms / 1000);
};

/** Whole listening seconds; re-renders once per second, not per level event. */
export function useElapsedSeconds(): number {
  return useStoreSelector(levelStore, elapsedSeconds, 0);
}

function applySnapshot(snapshot: AudioSnapshot): void {
  audioStore.setState((s) => ({ ...s, snapshot }));
  if (snapshot.state !== "listening") levelStore.setState(null);
}

function applyLevel(level: LevelUpdate): void {
  // Drop late events from a session that has already ended.
  if (level.sessionId !== audioStore.getState().snapshot.sessionId) return;
  levelStore.setState(level);
}

export async function refreshDevices(): Promise<void> {
  if (audioStore.getState().runtime !== "desktop") return;
  try {
    const devices = await service.devices();
    audioStore.setState((s) => ({ ...s, devices }));
  } catch (error) {
    audioStore.setState((s) => ({ ...s, devices: [], error: AppError.from(error).message }));
  }
}

/** Mount once in the operator root. */
export function useAudioSync(): void {
  useEffect(() => {
    const runtime = getRuntimeKind();
    audioStore.setState((s) => ({ ...s, runtime }));
    if (runtime !== "desktop") return;
    let cancelled = false;
    service.status().then((snap) => !cancelled && applySnapshot(snap), () => undefined);
    void refreshDevices();
    const stops = [
      listenEvent(AUDIO_EVENTS.status, audioSnapshotSchema, applySnapshot),
      listenEvent(AUDIO_EVENTS.level, levelUpdateSchema, applyLevel),
    ];
    // Devices come and go: refresh when the operator returns to the window.
    const onFocus = () => void refreshDevices();
    window.addEventListener("focus", onFocus);
    return () => {
      cancelled = true;
      stops.forEach((stop) => stop());
      window.removeEventListener("focus", onFocus);
    };
  }, []);
}

async function command(run: () => Promise<AudioSnapshot>): Promise<boolean> {
  audioStore.setState((s) => ({ ...s, busy: true, error: null }));
  try {
    applySnapshot(await run());
    return true;
  } catch (error) {
    const appError = AppError.from(error);
    audioStore.setState((s) => ({ ...s, error: appError.message }));
    // Resync: the native side is the source of truth.
    await service.status().then(applySnapshot, () => undefined);
    return false;
  } finally {
    audioStore.setState((s) => ({ ...s, busy: false }));
  }
}

const sessionId = () => audioStore.getState().snapshot.sessionId;

export const audioActions = {
  start: () => {
    const { deviceId, gain } = preferencesStore.getState().preferences.audio;
    return command(() => service.start(deviceId, gain));
  },
  pause: () => {
    const id = sessionId();
    return id ? command(() => service.pause(id)) : Promise.resolve(false);
  },
  resume: () => {
    const id = sessionId();
    return id ? command(() => service.resume(id)) : Promise.resolve(false);
  },
  stop: () => {
    const id = sessionId();
    return id ? command(() => service.stop(id)) : Promise.resolve(false);
  },
  /** Choose the input; switches the live session too, without restarting it. */
  selectDevice: (deviceId: string | null) => {
    updatePreferences((p) => ({ ...p, audio: { ...p.audio, deviceId } }));
    const id = sessionId();
    return id ? command(() => service.switchDevice(id, deviceId)) : Promise.resolve(true);
  },
  setGain: (gain: number) => {
    updatePreferences((p) => ({ ...p, audio: { ...p.audio, gain } }));
    return audioStore.getState().runtime === "desktop" ? command(() => service.setGain(gain)) : Promise.resolve(true);
  },
  clearError: () => audioStore.setState((s) => ({ ...s, error: null })),
};

/** Test helper. */
export function resetAudioState(): void {
  audioStore.setState(INITIAL);
  levelStore.setState(null);
}
