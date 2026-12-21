"use client";

import { useId } from "react";
import { RefreshCw } from "lucide-react";
import { Badge } from "@/core/components/Badge";
import { IconButton } from "@/core/components/Button";
import { Select, Slider } from "@/core/components/FormControls";
import { LevelMeter } from "@/core/components/LevelMeter";
import { Notice } from "@/core/components/Notice";
import { SettingGroup, SettingRow } from "@/core/components/SettingRow";
import { describeLevel } from "@/features/audio-listener/models/audioSession";
import { audioActions, refreshDevices, useAudio, useAudioLevel } from "@/features/audio-listener/viewmodels/audioStore";
import { usePreferences } from "@/features/settings/viewmodels/preferencesStore";

const PERMISSION_LABEL = {
  granted: { label: "Allowed", tone: "discovery" },
  notDetermined: { label: "Not asked yet", tone: "neutral" },
  denied: { label: "Blocked", tone: "warning" },
  unknown: { label: "Unknown", tone: "neutral" },
} as const;

export function AudioPanel() {
  const deviceId = useId();
  const gainId = useId();
  const { runtime, snapshot, devices } = useAudio();
  const level = useAudioLevel();
  const { preferences } = usePreferences();
  const desktop = runtime === "desktop";
  const listening = snapshot.state === "listening";
  const permission = PERMISSION_LABEL[snapshot.permission];
  const gain = preferences.audio.gain;

  return (
    <div className="flex flex-col gap-5">
      {!desktop && runtime !== "unknown" ? <Notice>Audio input needs the Voxlumeo desktop app.</Notice> : null}
      <SettingGroup title="Input">
        <SettingRow label="Input device" htmlFor={deviceId} description="A microphone, audio interface or sound-desk feed. Changing it during a session switches without restarting.">
          <div className="flex w-full gap-2 @lg:w-auto">
            <Select
              id={deviceId}
              disabled={!desktop}
              value={preferences.audio.deviceId ?? ""}
              onChange={(e) => void audioActions.selectDevice(e.target.value || null)}
              options={[
                { value: "", label: "System default input" },
                ...(devices ?? []).map((d) => ({ value: d.id, label: d.isDefault ? `${d.name} (default)` : d.name })),
              ]}
            />
            <IconButton icon={RefreshCw} label="Refresh inputs" disabled={!desktop} onClick={() => void refreshDevices()} />
          </div>
        </SettingRow>
        <SettingRow
          label={`Input gain · ${gain.toFixed(2)}×`}
          htmlFor={gainId}
          description="Software gain before recognition. Prefer setting the level at the desk; use this to fine-tune."
        >
          <Slider
            id={gainId}
            min={0.25}
            max={8}
            step={0.25}
            value={gain}
            disabled={!desktop}
            ends={["Quieter", "Louder"]}
            onChange={(e) => void audioActions.setGain(Number(e.target.value))}
          />
        </SettingRow>
        <SettingRow
          label="Input level"
          description="Start listening in Live Workspace, then speak normally: the meter should sit around the middle and never reach the end."
          stacked
        >
          <LevelMeter label="Input level" value={listening ? (level?.level ?? 0) : 0} valueText={describeLevel(level, snapshot.state)} />
          <p className="mt-1 text-xs text-fg-muted">{describeLevel(level, snapshot.state)}</p>
        </SettingRow>
        <SettingRow label="Microphone access" description="macOS asks the first time you start listening. Change it in System Settings › Privacy & Security › Microphone.">
          <Badge tone={permission.tone}>{permission.label}</Badge>
        </SettingRow>
      </SettingGroup>

      <SettingGroup title="Listening">
        <SettingRow
          label="Start listening on launch"
          description="Voxlumeo never listens on its own. Every session starts when you choose Start."
          badge={<Badge tone="discovery">Always manual</Badge>}
        />
        <SettingRow
          label="Audio kept in memory"
          description="The last 30 seconds at most, cleared when you stop. Never saved to disk."
          badge={<Badge>30 s</Badge>}
        />
      </SettingGroup>
    </div>
  );
}
