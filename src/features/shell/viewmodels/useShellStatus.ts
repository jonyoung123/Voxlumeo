"use client";

import { formatElapsed, isCapturing } from "@/features/audio-listener/models/audioSession";
import { useAudioSession } from "@/features/audio-listener/viewmodels/useAudioSession";
import { useProgramSummary } from "@/features/presentation/viewmodels/useProgramSummary";
import type { BadgeTone } from "@/core/components/Badge";

export interface StatusItem {
  id: "microphone" | "program" | "overlay";
  label: string;
  /** Full sentence for assistive technology / tooltips. */
  description: string;
  tone: BadgeTone;
  dot: boolean;
}

/** Aggregates the always-visible operator status (mic, program, overlay). */
export function useShellStatus(): StatusItem[] {
  const audio = useAudioSession();
  const program = useProgramSummary();

  const mic: StatusItem = (() => {
    switch (audio.status) {
      case "listening":
        return { id: "microphone", label: `Listening ${formatElapsed(audio.elapsedMs)}`, description: "Microphone is on and listening.", tone: "live", dot: true };
      case "paused":
        return { id: "microphone", label: "Paused", description: "Listening is paused. The microphone stream is held but not processed.", tone: "warning", dot: true };
      case "starting":
        return { id: "microphone", label: "Starting…", description: "Starting the microphone.", tone: "warning", dot: true };
      case "degraded":
        return { id: "microphone", label: "Degraded", description: "Listening, but recognition is falling behind.", tone: "warning", dot: true };
      case "error":
        return { id: "microphone", label: "Mic error", description: "The microphone session stopped because of an error.", tone: "warning", dot: false };
      default:
        return { id: "microphone", label: "Mic off", description: "The microphone is off. Nothing is being captured.", tone: "neutral", dot: false };
    }
  })();
  // Defensive: never show a "live" mic indicator unless capture is actually active.
  if (!isCapturing(audio.status) && mic.tone === "live") mic.tone = "neutral";

  const programItem: StatusItem =
    program.visibility === "visible"
      ? { id: "program", label: program.locked ? "On air · locked" : "On air", description: `Audience output is showing ${program.label ?? "approved content"}.`, tone: "live", dot: true }
      : { id: "program", label: "Output blank", description: "Audience output is blank.", tone: "neutral", dot: false };

  const overlayItem: StatusItem =
    program.outputs.overlay === "running"
      ? { id: "overlay", label: `Overlay · ${program.outputs.overlayClients}`, description: `Broadcast overlay is running with ${program.outputs.overlayClients} connected source(s).`, tone: "accent", dot: true }
      : program.outputs.overlay === "error"
        ? { id: "overlay", label: "Overlay error", description: "Broadcast overlay service failed.", tone: "warning", dot: false }
        : { id: "overlay", label: "Overlay off", description: "Broadcast overlay service is off.", tone: "neutral", dot: false };

  return [mic, programItem, overlayItem];
}
