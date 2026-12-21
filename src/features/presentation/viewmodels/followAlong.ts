"use client";

import { useEffect } from "react";
import { getRuntimeKind } from "@/core/tauri/runtime";
import { listenEvent } from "@/core/tauri/events";
import { createStore, useStore } from "@/core/utils/createStore";
import { hasSession } from "@/features/audio-listener/models/audioSession";
import { useAudio } from "@/features/audio-listener/viewmodels/audioStore";
import { followMovedSchema, followStatusSchema, followView, type FollowMoved, type FollowStatus, type FollowView } from "../models/follow";
import { PRESENTATION_EVENTS, presentationService as service } from "../services/presentationService";
import { startFollowAt, useFollow as useTiming } from "./lyricFollow";
import { notify, useOutputs } from "./presentationStore";

/**
 * Follow along: mirror of the native follow mode, plus the countdown shown
 * while the operator's own change holds it off. Not persisted: it starts off
 * every launch.
 */
interface FollowAlongState {
  status: FollowStatus | null;
  /** Milliseconds until follow mode takes over again (counts down locally). */
  resumesInMs: number | null;
}

const INITIAL: FollowAlongState = { status: null, resumesInMs: null };
export const followAlongStore = createStore<FollowAlongState>(INITIAL);

const TICK_MS = 250;
let countdown: ReturnType<typeof setInterval> | null = null;

function stopCountdown(): void {
  if (countdown !== null) clearInterval(countdown);
  countdown = null;
}

/** Apply a native status. Exported for tests. */
export function applyFollowStatus(status: FollowStatus): void {
  stopCountdown();
  followAlongStore.setState({ status, resumesInMs: status.resumesInMs });
  if (status.resumesInMs === null) return;
  countdown = setInterval(() => {
    followAlongStore.setState((s) => {
      const left = (s.resumesInMs ?? 0) - TICK_MS;
      if (left > 0) return { ...s, resumesInMs: left };
      stopCountdown();
      return { ...s, resumesInMs: null };
    });
  }, TICK_MS);
}

/**
 * Follow along moved the output. For a song with timed (LRC) lyrics, follow
 * the timing from the line it found; re-align if timing is already running.
 * Exported for tests.
 */
export function onFollowMoved(moved: FollowMoved): void {
  if (!followAlongStore.getState().status?.enabled || moved.positionMs === null) return;
  if (startFollowAt(moved.blockIndex, moved.positionMs, moved.revision)) {
    notify("Found the line. Following the recording's timing from here; nudge ±0.25 s if it runs early or late.");
  }
}

/** Mount once in the operator root. */
export function useFollowAlongSync(): void {
  useEffect(() => {
    if (getRuntimeKind() !== "desktop") return;
    let cancelled = false;
    service.followStatus().then(
      (status) => !cancelled && applyFollowStatus(status),
      () => undefined,
    );
    const stops = [
      listenEvent(PRESENTATION_EVENTS.followStatus, followStatusSchema, applyFollowStatus),
      listenEvent(PRESENTATION_EVENTS.followMoved, followMovedSchema, onFollowMoved),
    ];
    return () => {
      cancelled = true;
      stops.forEach((stop) => stop());
      stopCountdown();
    };
  }, []);
}

export async function setFollowAlong(enabled: boolean): Promise<void> {
  try {
    applyFollowStatus(await service.setFollowMode(enabled));
    notify(
      enabled
        ? "Follow along is on. It finds the line being sung; any change you make holds it off for 5 seconds."
        : "Follow along is off. Move the lines yourself.",
    );
  } catch {
    notify("Follow along needs the Voxlumeo desktop app.", "warning");
  }
}

export function useFollowAlong(): { enabled: boolean; view: FollowView } {
  const { status, resumesInMs } = useStore(followAlongStore, () => INITIAL);
  const { program } = useOutputs();
  const { snapshot } = useAudio();
  const { anchor } = useTiming();
  return {
    enabled: status?.enabled ?? false,
    view: followView(status, program, hasSession(snapshot.state), resumesInMs, anchor !== null),
  };
}
