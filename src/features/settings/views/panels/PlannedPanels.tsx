"use client";

import Link from "next/link";
import { ArrowRight, Copy, Download, Gauge } from "lucide-react";
import { useId } from "react";
import { Badge } from "@/core/components/Badge";
import { Button } from "@/core/components/Button";
import { Select, Slider, TextField } from "@/core/components/FormControls";
import { LevelMeter } from "@/core/components/LevelMeter";
import { SettingGroup, SettingRow } from "@/core/components/SettingRow";
import { Switch } from "@/core/components/Switch";

/*
 * Settings for features that are not built yet (Phases 3–6). Every control is
 * disabled and labelled as such by the panel header; none of them is wired to
 * state, storage, IPC or the network.
 */

const switchRow = "py-4 first:pt-0 last:pb-0";
const noop = () => {};

export function AudioPanel() {
  const deviceId = useId();
  return (
    <div className="flex flex-col gap-5">
      <SettingGroup title="Input">
        <SettingRow label="Input device" htmlFor={deviceId} description="A microphone, audio interface or sound-desk feed.">
          <Select id={deviceId} disabled options={[{ value: "", label: "No devices — capture not built yet" }]} />
        </SettingRow>
        <SettingRow label="Input level" description="Calibrate so normal speech sits in the middle of the meter." stacked>
          <div className="flex flex-col gap-2 @lg:flex-row @lg:items-center">
            <LevelMeter label="Input level" value={0} valueText="No signal, capture not available" className="flex-1" />
            <Button icon={Gauge} disabled>
              Calibrate
            </Button>
          </div>
        </SettingRow>
      </SettingGroup>

      <SettingGroup title="Listening">
        <SettingRow
          label="Start listening on launch"
          description="Voxlumeo never listens on its own. Every session starts when you choose Start."
          badge={<Badge tone="discovery">Always manual</Badge>}
        />
        <Switch
          className={switchRow}
          label="Keep listening while minimised"
          description="Off by default. A recording indicator stays visible whenever Voxlumeo is listening."
          checked={false}
          onChange={noop}
          disabled
        />
      </SettingGroup>
    </div>
  );
}

export function RecognitionPanel() {
  const sensitivityId = useId();
  const cooldownId = useId();
  const focusId = useId();
  return (
    <div className="flex flex-col gap-5">
      <SettingGroup title="Speech model">
        <SettingRow
          label="Local speech model"
          description="Speech is transcribed on this device with whisper.cpp. You'll see the download size and source before anything is downloaded."
          badge={<Badge>Not installed</Badge>}
        >
          <Button icon={Download} disabled>
            Download…
          </Button>
        </SettingRow>
      </SettingGroup>

      <SettingGroup title="Suggestions">
        <SettingRow label="Default focus" htmlFor={focusId} description="What a new session listens for. You can change it at any time in Live Workspace.">
          <Select
            id={focusId}
            disabled
            options={[{ value: "auto", label: "Auto — music, Scripture and books" }]}
          />
        </SettingRow>
        <SettingRow label="Suggestion sensitivity" htmlFor={sensitivityId} description="Fewer, stronger matches or more, looser ones." stacked>
          <Slider id={sensitivityId} disabled min={0} max={100} defaultValue={50} ends={["Fewer, surer", "More, looser"]} />
        </SettingRow>
        <SettingRow label="Repeat cooldown" htmlFor={cooldownId} description="How long a dismissed suggestion stays quiet.">
          <Select id={cooldownId} disabled options={[{ value: "120", label: "2 minutes" }]} />
        </SettingRow>
      </SettingGroup>

      <SettingGroup title="Online providers">
        <Switch
          className={switchRow}
          label="Identify recorded music online"
          description="Sends a short audio fingerprint to an experimental provider, only after you agree. Off by default."
          checked={false}
          onChange={noop}
          disabled
        />
        <Switch
          className={switchRow}
          label="Look up lyrics online"
          description="Sends a song title and artist to LRCLIB. Never sends audio."
          checked={false}
          onChange={noop}
          disabled
        />
      </SettingGroup>
    </div>
  );
}

export function PresentationPanel() {
  const urlId = useId();
  const presetId = useId();
  const displayId = useId();
  return (
    <div className="flex flex-col gap-5">
      <SettingGroup title="Broadcast overlay (OBS)">
        <Switch
          className={switchRow}
          label="Broadcast overlay"
          description="A transparent Browser Source that shows only approved content above your camera."
          checked={false}
          onChange={noop}
          disabled
        />
        <SettingRow
          label="Browser Source URL"
          htmlFor={urlId}
          description="Local to this computer only (127.0.0.1). Paste it into OBS → Sources → Browser."
          stacked
        >
          <TextField
            id={urlId}
            readOnly
            disabled
            placeholder="Available once the overlay is running"
            action={
              <Button icon={Copy} disabled>
                Copy
              </Button>
            }
          />
        </SettingRow>
        <SettingRow label="Overlay style" htmlFor={presetId} description="Lower-third lyrics, Scripture or book quotation.">
          <Select id={presetId} disabled options={[{ value: "lower-third", label: "Lower third" }]} />
        </SettingRow>
      </SettingGroup>

      <SettingGroup title="Projector">
        <SettingRow label="Audience display" htmlFor={displayId} description="An optional full-screen window on a second monitor.">
          <Select id={displayId} disabled options={[{ value: "", label: "Display selection not built yet" }]} />
        </SettingRow>
      </SettingGroup>

      <Link
        href="/presentation"
        className="inline-flex items-center gap-1.5 self-start rounded-control text-sm font-bold text-accent-fg underline-offset-4 hover:underline"
      >
        Open the Presentation workspace <ArrowRight aria-hidden className="size-4" />
      </Link>
    </div>
  );
}
