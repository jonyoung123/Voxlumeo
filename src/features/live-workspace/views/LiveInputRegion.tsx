"use client";

import { Mic, Pause, Play, RefreshCw, Square, Timer } from "lucide-react";
import { Badge } from "@/core/components/Badge";
import { Button, IconButton } from "@/core/components/Button";
import { Select } from "@/core/components/FormControls";
import { LevelMeter } from "@/core/components/LevelMeter";
import { Notice } from "@/core/components/Notice";
import { Panel } from "@/core/components/Panel";
import { usePreferences } from "@/features/settings/viewmodels/preferencesStore";
import { describeLevel, formatElapsed, hasSession } from "@/features/audio-listener/models/audioSession";
import {
  audioActions,
  refreshDevices,
  useAudio,
  useAudioLevel,
  useElapsedSeconds,
} from "@/features/audio-listener/viewmodels/audioStore";
import { describeSound } from "@/features/recognition/models/recognition";
import { useRecognition } from "@/features/recognition/viewmodels/recognitionStore";
import { RecognitionFocusSelector } from "@/features/recognition/views/RecognitionFocusSelector";
import { TranscriptView } from "@/features/recognition/views/TranscriptView";

const STATE_BADGE = {
  idle: { label: "Stopped", tone: "neutral" },
  starting: { label: "Starting", tone: "warning" },
  listening: { label: "Listening", tone: "live" },
  paused: { label: "Paused", tone: "warning" },
  interrupted: { label: "Input lost", tone: "warning" },
  stopping: { label: "Stopping", tone: "warning" },
} as const;

export function LiveInputRegion() {
  const { runtime, snapshot, devices, busy, error } = useAudio();
  const { preferences } = usePreferences();
  const level = useAudioLevel();
  const seconds = useElapsedSeconds();
  const desktop = runtime === "desktop";
  const state = snapshot.state;
  const session = hasSession(state);
  const badge = STATE_BADGE[state];
  const selected = preferences.audio.deviceId ?? "";
  const deviceOptions = [
    { value: "", label: "System default input" },
    ...(devices ?? []).map((d) => ({ value: d.id, label: d.isDefault ? `${d.name} (default)` : d.name })),
  ];
  if (selected && devices && !devices.some((d) => d.id === selected)) {
    deviceOptions.push({ value: selected, label: "Saved input (not connected)" });
  }
  const meterValue = state === "listening" ? (level?.level ?? 0) : 0;
  const levelText = describeLevel(level, state);
  const { status } = useRecognition();
  const sound = state === "listening" ? describeSound(status?.sound ?? null) : null;

  return (
    <Panel
      title="Live input"
      className="flex-1"
      bodyClassName="gap-5"
      actions={
        <Badge tone={badge.tone} dot={state === "listening"}>
          {badge.label}
        </Badge>
      }
    >
      <div className="flex flex-col gap-3">
        <div className="flex items-end gap-2">
          <label className="flex min-w-0 flex-1 flex-col gap-1 text-xs font-bold text-fg-muted">
            Input
            <Select
              className="@lg:w-full"
              value={selected}
              disabled={!desktop || busy}
              onChange={(e) => void audioActions.selectDevice(e.target.value || null)}
              options={deviceOptions}
            />
          </label>
          <IconButton icon={RefreshCw} label="Refresh inputs" disabled={!desktop} onClick={() => void refreshDevices()} />
        </div>
        <dl className="grid grid-cols-2 gap-3 text-sm">
          <div className="min-w-0 rounded-control bg-sunken px-3 py-2">
            <dt className="text-xs font-bold text-fg-muted">Listening to</dt>
            <dd className="truncate font-bold text-fg">{session ? (snapshot.device?.name ?? "—") : "Nothing"}</dd>
          </div>
          <div className="rounded-control bg-sunken px-3 py-2">
            <dt className="flex items-center gap-1 text-xs font-bold text-fg-muted">
              <Timer aria-hidden className="size-3.5" /> Elapsed
            </dt>
            <dd className="font-bold tabular-nums text-fg">
              <time dateTime={`PT${seconds}S`}>{formatElapsed(seconds * 1000)}</time>
            </dd>
          </div>
        </dl>
      </div>

      <div>
        <LevelMeter label="Input level" value={meterValue} valueText={levelText} />
        <div className="mt-1.5 flex flex-wrap items-center justify-between gap-2 text-xs text-fg-muted">
          <p aria-hidden>{levelText}</p>
          {sound ? (
            <p title="Used only to decide which recognisers to run first. Never shown to the audience.">
              Sounds like: <strong className="text-fg">{sound.label}</strong> ({sound.detail})
            </p>
          ) : null}
        </div>
      </div>

      <RecognitionFocusSelector />

      <div className="flex flex-wrap gap-2">
        {!session ? (
          <Button variant="primary" icon={Mic} disabled={!desktop || busy} className="flex-1" onClick={() => void audioActions.start()}>
            Start listening
          </Button>
        ) : state === "listening" ? (
          <Button icon={Pause} disabled={busy} className="flex-1" onClick={() => void audioActions.pause()}>
            Pause
          </Button>
        ) : (
          <Button
            variant="primary"
            icon={Play}
            disabled={busy || state === "starting"}
            className="flex-1"
            onClick={() => void audioActions.resume()}
          >
            Resume
          </Button>
        )}
        <Button icon={Square} disabled={!session || busy} onClick={() => void audioActions.stop()}>
          Stop
        </Button>
      </div>

      {!desktop && runtime !== "unknown" ? <Notice>Listening needs the Voxlumeo desktop app.</Notice> : null}
      {snapshot.issue ? (
        <Notice tone="warning" title={state === "interrupted" ? "Input lost" : "Microphone"}>
          {snapshot.issue.message}
        </Notice>
      ) : error ? (
        <Notice tone="warning">{error}</Notice>
      ) : null}
      {desktop && snapshot.permission === "notDetermined" && !session ? (
        <p className="text-xs text-fg-muted">macOS will ask for microphone access the first time you start.</p>
      ) : null}

      <TranscriptView />
    </Panel>
  );
}
