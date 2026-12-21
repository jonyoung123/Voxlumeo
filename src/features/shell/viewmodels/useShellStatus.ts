"use client";

import { formatElapsed } from "@/features/audio-listener/models/audioSession";
import { useAudio, useElapsedSeconds } from "@/features/audio-listener/viewmodels/audioStore";
import { useProgramSummary } from "@/features/presentation/viewmodels/presentationStore";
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
  const { snapshot } = useAudio();
  const seconds = useElapsedSeconds();
  const program = useProgramSummary();

  const mic: StatusItem = (() => {
    switch (snapshot.state) {
      case "listening":
        return { id: "microphone", label: `Listening ${formatElapsed(seconds * 1000)}`, description: `Microphone is on: listening to ${snapshot.device?.name ?? "the input"}.`, tone: "live", dot: true };
      case "paused":
        return { id: "microphone", label: "Paused", description: "Listening is paused. Nothing is being captured until you resume.", tone: "warning", dot: true };
      case "starting":
        return { id: "microphone", label: "Starting…", description: "Starting the microphone.", tone: "warning", dot: true };
      case "stopping":
        return { id: "microphone", label: "Stopping…", description: "Stopping and clearing the session.", tone: "warning", dot: false };
      case "interrupted":
        return { id: "microphone", label: "Input lost", description: snapshot.issue?.message ?? "The audio input was lost. Resume or choose another input.", tone: "warning", dot: false };
      default:
        return snapshot.issue
          ? { id: "microphone", label: "Mic problem", description: snapshot.issue.message, tone: "warning", dot: false }
          : { id: "microphone", label: "Mic off", description: "The microphone is off. Nothing is being captured.", tone: "neutral", dot: false };
    }
  })();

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
