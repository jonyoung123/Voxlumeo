"use client";

import { Keyboard } from "lucide-react";
import { GuideLink } from "@/core/components/GuideLink";
import { Kbd } from "@/core/components/Kbd";
import { Notice } from "@/core/components/Notice";
import { PageHeader } from "@/core/components/PageHeader";
import { Panel } from "@/core/components/Panel";
import { formatChord } from "@/core/keyboard/shortcuts";
import { useIsMac } from "@/core/keyboard/useIsMac";
import { OUTPUT_SHORTCUT_LIST } from "../models/shortcuts";
import { useOutputs } from "../viewmodels/presentationStore";
import { PreviewMonitor, ProgramMonitor } from "./Monitors";
import { NdiPanel } from "./NdiPanel";
import { OverlaySetupPanel, ProjectorPanel, QueuePanel, StyleEditor } from "./OutputPanels";

export function PresentationView() {
  const { runtime } = useOutputs();
  return (
    <div className="@container flex flex-col gap-4">
      <PageHeader
        title="Presentation"
        description="Prepare in preview, then take live. Only what you take live reaches OBS, NDI or the projector."
        actions={<GuideLink href="/guide#obs-overlay" />}
      />
      {runtime === "browser" ? (
        <Notice title="Browser preview">
          Outputs, the OBS overlay and the projector window run in the Voxlumeo desktop app. Here you can look around
          and read the setup steps.
        </Notice>
      ) : null}
      <div className="grid grid-cols-[minmax(0,1fr)] gap-4 @4xl:grid-cols-2">
        <PreviewMonitor />
        <ProgramMonitor />
      </div>
      <div className="grid grid-cols-[minmax(0,1fr)] items-start gap-4 @4xl:grid-cols-2">
        <div className="flex min-w-0 flex-col gap-4">
          <QueuePanel />
          <OverlaySetupPanel />
          <ProjectorPanel />
          <NdiPanel />
        </div>
        <div className="flex min-w-0 flex-col gap-4">
          <StyleEditor />
          <ShortcutsPanel />
        </div>
      </div>
    </div>
  );
}

function ShortcutsPanel() {
  const mac = useIsMac();
  return (
    <Panel title="Keyboard" description="Work anywhere in Voxlumeo except while typing in a field.">
      <dl className="flex flex-col gap-2 text-sm">
        {OUTPUT_SHORTCUT_LIST.map((s) => (
          <div key={s.id} className="flex items-center justify-between gap-3">
            <dt className="flex items-center gap-2 text-fg">
              {s.affectsAudience ? <span className="size-2 rounded-full bg-live" aria-hidden /> : <Keyboard aria-hidden className="size-3.5 text-fg-muted" />}
              {s.label}
              {s.affectsAudience ? <span className="sr-only">(changes the audience output)</span> : null}
            </dt>
            <dd>
              <Kbd keys={formatChord(s.chord, mac)} />
            </dd>
          </div>
        ))}
      </dl>
      <p className="mt-3 text-xs text-fg-muted">A red dot marks keys that change what the audience sees.</p>
    </Panel>
  );
}
