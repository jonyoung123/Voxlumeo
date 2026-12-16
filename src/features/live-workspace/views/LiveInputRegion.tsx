"use client";

import { Mic, Pause, Square, Timer } from "lucide-react";
import { Badge } from "@/core/components/Badge";
import { Button } from "@/core/components/Button";
import { LevelMeter } from "@/core/components/LevelMeter";
import { Notice } from "@/core/components/Notice";
import { Panel } from "@/core/components/Panel";
import { formatElapsed, isCapturing, type CaptureUnavailableReason } from "@/features/audio-listener/models/audioSession";
import { useAudioSession } from "@/features/audio-listener/viewmodels/useAudioSession";
import { RecognitionFocusSelector } from "@/features/recognition/views/RecognitionFocusSelector";

const UNAVAILABLE_COPY: Record<CaptureUnavailableReason, string> = {
  not_implemented:
    "Microphone capture isn't available in this build yet. Manual search, reading and presentation will work without it.",
  browser_preview: "Listening needs the Voxlumeo desktop app.",
  permission_denied: "Microphone access was denied. Allow Voxlumeo in your system privacy settings, then try again.",
  no_input_device: "No input device was found. Connect a microphone or audio interface.",
};

export function LiveInputRegion() {
  const audio = useAudioSession();
  const capturing = isCapturing(audio.status);
  const unavailable = audio.capture.available ? null : audio.capture.reason;

  return (
    <Panel
      title="Live input"
      className="flex-1"
      bodyClassName="gap-5"
      actions={
        <Badge tone={capturing ? "live" : "neutral"} dot={capturing}>
          {capturing ? "Listening" : "Stopped"}
        </Badge>
      }
    >
      <dl className="grid grid-cols-2 gap-3 text-sm">
        <div className="min-w-0 rounded-control bg-sunken px-3 py-2">
          <dt className="text-xs font-bold text-fg-muted">Input</dt>
          <dd className="truncate font-bold text-fg">{audio.deviceName ?? "None selected"}</dd>
        </div>
        <div className="rounded-control bg-sunken px-3 py-2">
          <dt className="flex items-center gap-1 text-xs font-bold text-fg-muted">
            <Timer aria-hidden className="size-3.5" /> Elapsed
          </dt>
          <dd className="font-bold tabular-nums text-fg">
            <time dateTime={`PT${Math.floor(audio.elapsedMs / 1000)}S`}>{formatElapsed(audio.elapsedMs)}</time>
          </dd>
        </div>
      </dl>

      <div>
        <LevelMeter
          label="Input level"
          value={0}
          valueText={capturing ? "Level unavailable" : "No signal, not listening"}
        />
        <p className="mt-1.5 text-xs text-fg-muted">No signal — not listening.</p>
      </div>

      <RecognitionFocusSelector />

      <div className="flex flex-wrap gap-2">
        <Button variant="primary" icon={Mic} disabled={!!unavailable || capturing} className="flex-1">
          Start listening
        </Button>
        <Button icon={Pause} disabled={!capturing} aria-label="Pause listening">
          Pause
        </Button>
        <Button icon={Square} disabled={!capturing} aria-label="Stop listening">
          Stop
        </Button>
      </div>

      {unavailable ? <Notice tone="info">{UNAVAILABLE_COPY[unavailable]}</Notice> : null}

      <section aria-labelledby="transcript-heading" className="flex min-h-32 flex-1 flex-col">
        <h3 id="transcript-heading" className="text-sm font-bold text-fg">
          Transcript
        </h3>
        <div
          aria-live="off"
          className="mt-2 flex flex-1 items-center justify-center rounded-control border border-dashed border-line-strong p-4 text-center text-sm text-fg-muted"
        >
          The transcript appears here while you listen. It stays in memory only and is cleared when you stop.
        </div>
      </section>
    </Panel>
  );
}
