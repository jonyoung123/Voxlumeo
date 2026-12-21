"use client";

import { useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  Copy,
  Eye,
  ListX,
  MonitorUp,
  Play,
  Projector,
  RefreshCw,
  RotateCcw,
  Send,
  Square,
  Trash2,
} from "lucide-react";
import { Badge } from "@/core/components/Badge";
import { Button, IconButton } from "@/core/components/Button";
import { Select, Slider } from "@/core/components/FormControls";
import { Notice } from "@/core/components/Notice";
import { Panel } from "@/core/components/Panel";
import { SegmentedControl } from "@/core/components/SegmentedControl";
import { Switch } from "@/core/components/Switch";
import { PLATES, STAGE_LAYOUTS, TEXT_ALIGNS, renderFor, type OutputTarget } from "../models/program";
import {
  QUEUE_LIMIT,
  goLive,
  moveInQueue,
  previewContent,
  removeFromQueue,
  clearQueue,
  useOutputs,
  useQueue,
} from "../viewmodels/presentationStore";
import { useOverlaySetup, useProjectorSetup, useStyleEditor } from "../viewmodels/useOutputSetup";
import { StageRenderer, type StageBackdrop } from "./StageRenderer";

export function QueuePanel() {
  const queue = useQueue();
  const { runtime, busy, program } = useOutputs();
  const desktop = runtime === "desktop";
  return (
    <Panel
      title="Queue"
      description={`Approved for later. Each item still needs Take live. ${queue.length} of ${QUEUE_LIMIT}.`}
      actions={
        queue.length > 0 ? (
          <Button size="sm" variant="ghost" icon={ListX} onClick={clearQueue}>
            Clear
          </Button>
        ) : null
      }
    >
      {queue.length === 0 ? (
        <p className="text-sm text-fg-muted">Nothing queued. Use Queue in the Bible, Music or Books readers.</p>
      ) : (
        <ol className="flex flex-col gap-2">
          {queue.map((item, i) => (
            <li key={item.id} className="flex flex-wrap items-center gap-2 rounded-control border border-line p-2">
              <div className="min-w-0 flex-1">
                <p className="truncate text-sm font-bold text-fg">{item.title}</p>
                {item.subtitle ? <p className="truncate text-xs text-fg-muted">{item.subtitle}</p> : null}
              </div>
              <div className="flex items-center gap-1">
                <IconButton icon={Eye} label={`Preview ${item.title}`} size="sm" variant="ghost" disabled={!desktop} onClick={() => void previewContent(item.ref)} />
                <IconButton
                  icon={Send}
                  label={`Take ${item.title} live`}
                  size="sm"
                  variant="ghost"
                  disabled={!desktop || busy || program?.locked}
                  onClick={async () => {
                    if (await goLive(item.ref, item.title)) removeFromQueue(item.id);
                  }}
                />
                <IconButton icon={ArrowUp} label="Move up" size="sm" variant="ghost" disabled={i === 0} onClick={() => moveInQueue(item.id, -1)} />
                <IconButton icon={ArrowDown} label="Move down" size="sm" variant="ghost" disabled={i === queue.length - 1} onClick={() => moveInQueue(item.id, 1)} />
                <IconButton icon={Trash2} label={`Remove ${item.title}`} size="sm" variant="ghost" onClick={() => removeFromQueue(item.id)} />
              </div>
            </li>
          ))}
        </ol>
      )}
    </Panel>
  );
}

const OBS_STEPS = [
  "Start the overlay and copy its URL.",
  "In OBS, add Sources › Browser. Paste the URL (do not tick Local file).",
  "Set width and height to your canvas, for example 1920 × 1080.",
  "Place the Browser source above your camera in the source list and make sure it is visible.",
  "Use Take live here. Blank makes the overlay fully transparent.",
];

export function OverlaySetupPanel() {
  const overlay = useOverlaySetup();
  const { status } = overlay;
  const running = status?.state === "running";

  return (
    <Panel
      title="OBS overlay"
      description="A transparent Browser source served only on this computer (127.0.0.1)."
      actions={
        <Badge tone={running ? "discovery" : status?.state === "error" ? "warning" : "neutral"} icon={MonitorUp}>
          {running ? `Running · ${status.clients} connected` : status?.state === "error" ? "Problem" : "Off"}
        </Badge>
      }
      bodyClassName="gap-4"
    >
      {!overlay.desktop ? <Notice>The overlay server runs in the Voxlumeo desktop app.</Notice> : null}
      {status?.issue ? (
        <Notice tone="warning" title="Overlay problem">
          {status.issue.message}
          {status.issue.code === "port_in_use" ? (
            <Button size="sm" className="mt-2" disabled={overlay.busy} onClick={() => void overlay.start(true)}>
              Use any free port
            </Button>
          ) : null}
        </Notice>
      ) : null}
      <div className="flex flex-wrap gap-2">
        {running ? (
          <Button icon={Square} disabled={overlay.busy} onClick={() => void overlay.stop()}>
            Stop overlay
          </Button>
        ) : (
          <Button variant="primary" icon={Play} disabled={!overlay.desktop || overlay.busy} onClick={() => void overlay.start()}>
            Start overlay
          </Button>
        )}
      </div>
      <div className="flex flex-col gap-1">
        <label htmlFor="overlay-url" className="text-sm font-bold text-fg">
          Browser source URL
        </label>
        <div className="flex gap-2">
          <input
            id="overlay-url"
            readOnly
            value={status?.url ?? "Start the overlay to get its URL"}
            onFocus={(e) => e.currentTarget.select()}
            className="min-h-10 min-w-0 flex-1 rounded-control border border-line-strong bg-sunken px-3 font-mono text-[0.8125rem] text-fg"
          />
          <IconButton icon={Copy} label="Copy URL" disabled={!status?.url} onClick={() => void overlay.copyUrl()} />
        </div>
        <p className="text-xs text-fg-muted">
          Treat the URL like a key: anyone on this computer with it can view the overlay. It cannot control Voxlumeo.
          Up to {status?.maxClients ?? 8} sources can connect.
        </p>
      </div>
      <details className="rounded-control border border-line">
        <summary className="flex min-h-10 cursor-pointer items-center px-3 text-sm font-bold text-fg">Port and access key</summary>
        <div className="flex flex-col gap-3 border-t border-line p-3">
          <div className="flex flex-wrap items-end gap-2">
            <label className="flex flex-col gap-1 text-sm font-bold text-fg">
              Preferred port
              <input
                inputMode="numeric"
                value={overlay.port}
                onChange={(e) => overlay.setPort(e.target.value.trim())}
                aria-invalid={!overlay.portValid}
                className="min-h-10 w-28 rounded-control border border-line-strong bg-surface px-3 font-mono text-sm text-fg"
              />
            </label>
            <Button disabled={!overlay.desktop || !overlay.portValid || overlay.busy} onClick={() => void overlay.savePort()}>
              Save port
            </Button>
          </div>
          {!overlay.portValid ? <p className="text-xs text-warning-fg">Use a port from 1024 to 65535.</p> : null}
          <div>
            <Button icon={RefreshCw} disabled={!overlay.desktop || overlay.busy} onClick={() => void overlay.rotateToken()}>
              New access key
            </Button>
            <p className="mt-1 text-xs text-fg-muted">Changes the URL. Connected sources stop and must use the new URL.</p>
          </div>
        </div>
      </details>
      <details className="rounded-control border border-line" open={!running}>
        <summary className="flex min-h-10 cursor-pointer items-center px-3 text-sm font-bold text-fg">Add it to OBS</summary>
        <ol className="list-decimal border-t border-line py-3 pr-3 pl-8 text-sm text-fg-muted">
          {OBS_STEPS.map((step) => (
            <li key={step} className="py-0.5">
              {step}
            </li>
          ))}
        </ol>
      </details>
    </Panel>
  );
}

export function ProjectorPanel() {
  const projector = useProjectorSetup();
  const { status } = projector;
  return (
    <Panel
      title="Projector window"
      description="Optional. A separate audience window that shows only approved content."
      actions={<Badge icon={Projector}>{status.open ? (status.fullscreen ? "Open · fullscreen" : "Open") : "Closed"}</Badge>}
      bodyClassName="gap-3"
    >
      {!projector.desktop ? <Notice>The projector window needs the Voxlumeo desktop app.</Notice> : null}
      {projector.error ? <Notice tone="warning">{projector.error}</Notice> : null}
      <div className="flex flex-wrap items-end gap-2">
        <label className="flex min-w-48 flex-1 flex-col gap-1 text-sm font-bold text-fg">
          Display
          <Select
            className="@lg:w-full"
            disabled={!projector.desktop || projector.monitors.length === 0}
            value={projector.selected?.id ?? ""}
            onChange={(e) => projector.select(e.target.value)}
            options={
              projector.monitors.length
                ? projector.monitors.map((m) => ({
                    value: m.id,
                    label: `${m.name} · ${m.width}×${m.height}${m.primary ? " (main)" : ""}`,
                  }))
                : [{ value: "", label: "No displays found" }]
            }
          />
        </label>
        <IconButton icon={RefreshCw} label="Refresh displays" disabled={!projector.desktop} onClick={projector.refresh} />
      </div>
      {projector.monitors.length === 1 ? (
        <p className="text-xs text-fg-muted">Only one display is connected. The window opens on it; use the monitors here to check output.</p>
      ) : null}
      <Switch label="Fullscreen" description="Press Esc in the projector window to leave fullscreen." checked={projector.fullscreen} onChange={projector.setFullscreen} disabled={!projector.desktop} />
      <div className="flex flex-wrap gap-2">
        <Button variant="primary" icon={Projector} disabled={!projector.desktop} onClick={() => void projector.open()}>
          {status.open ? "Move / refresh window" : "Open projector"}
        </Button>
        {status.open ? (
          <Button icon={Square} onClick={() => void projector.close()}>
            Close projector
          </Button>
        ) : null}
      </div>
      <p className="text-xs text-fg-muted">Opening or closing the window does not change what is live or stop listening.</p>
    </Panel>
  );
}

const LAYOUT_LABELS = { lowerThird: "Lower third", center: "Center", fullscreen: "Full screen" } as const;
const ALIGN_LABELS = { left: "Left", center: "Center", right: "Right" } as const;
const PLATE_LABELS = { none: "None", translucent: "Translucent", solid: "Solid" } as const;

export function StyleEditor() {
  const [target, setTarget] = useState<OutputTarget>("overlay");
  const [backdrop, setBackdrop] = useState<StageBackdrop>("camera");
  const editor = useStyleEditor(target);
  const { style } = editor;
  const sample = renderFor(
    {
      contentRef: { kind: "song", songId: "sample" },
      kind: "song",
      title: "Sample",
      subtitle: "",
      blocks: [{ label: "Sample", lines: ["Amazing grace, how sweet the sound", "That saved a wretch like me"], meta: "Amazing Grace · John Newton" }],
    },
    0,
    true,
    style,
  );

  return (
    <Panel
      title="Output style"
      description="Edits stay private until you apply them to the live output."
      actions={editor.dirty ? <Badge tone="warning">Not applied</Badge> : <Badge>Applied</Badge>}
      bodyClassName="gap-4"
    >
      <SegmentedControl<OutputTarget>
        label="Output"
        options={[
          { value: "overlay", label: "OBS overlay" },
          { value: "projector", label: "Projector" },
        ]}
        value={target}
        onChange={setTarget}
      />
      <StageRenderer payload={sample} backdrop={backdrop} label="Style sample" className="rounded-control border border-line" />
      <SegmentedControl<StageBackdrop>
        label="Sample background"
        options={[
          { value: "camera", label: "Video" },
          { value: "checker", label: "Transparent" },
        ]}
        value={backdrop}
        onChange={setBackdrop}
      />
      <div className="flex flex-wrap gap-x-5 gap-y-3">
        <SegmentedControl
          label="Position"
          options={STAGE_LAYOUTS.map((value) => ({ value, label: LAYOUT_LABELS[value] }))}
          value={style.layout}
          onChange={(layout) => editor.update({ layout })}
        />
        <SegmentedControl
          label="Alignment"
          options={TEXT_ALIGNS.map((value) => ({ value, label: ALIGN_LABELS[value] }))}
          value={style.align}
          onChange={(align) => editor.update({ align })}
        />
        <SegmentedControl
          label="Text background"
          options={PLATES.map((value) => ({ value, label: PLATE_LABELS[value] }))}
          value={style.plate}
          onChange={(plate) => editor.update({ plate })}
        />
      </div>
      <div className="grid gap-4 @lg:grid-cols-2">
        <label className="flex flex-col gap-1 text-sm font-bold text-fg">
          Text size · {Math.round(style.fontScale * 100)}%
          <Slider
            className="@lg:w-full"
            min={0.5}
            max={2.5}
            step={0.05}
            value={style.fontScale}
            ends={["Smaller", "Larger"]}
            onChange={(e) => editor.update({ fontScale: Number(e.target.value) })}
          />
        </label>
        <label className="flex flex-col gap-1 text-sm font-bold text-fg">
          Safe margin · {style.margin}%
          <Slider
            className="@lg:w-full"
            min={0}
            max={20}
            step={1}
            value={style.margin}
            ends={["Edge", "Inset"]}
            onChange={(e) => editor.update({ margin: Number(e.target.value) })}
          />
        </label>
      </div>
      <Switch
        label="Show reference or title"
        description="e.g. “John 3:16 · WEB” under the text."
        checked={style.showMeta}
        onChange={(showMeta) => editor.update({ showMeta })}
      />
      <div className="flex flex-wrap gap-2">
        <Button variant="live" icon={Send} disabled={!editor.desktop || !editor.dirty || editor.busy} onClick={() => void editor.apply()}>
          Apply to {target === "overlay" ? "overlay" : "projector"}
        </Button>
        <Button variant="ghost" disabled={!editor.dirty} onClick={editor.reset}>
          Discard changes
        </Button>
        <Button variant="ghost" icon={RotateCcw} onClick={editor.defaults}>
          Defaults
        </Button>
      </div>
    </Panel>
  );
}
