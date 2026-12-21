"use client";

import Link from "next/link";
import { MonitorUp, Projector } from "lucide-react";
import { Badge } from "@/core/components/Badge";
import { Panel } from "@/core/components/Panel";
import { useProgramSummary } from "@/features/presentation/viewmodels/presentationStore";
import { PreviewMonitor, ProgramMonitor } from "@/features/presentation/views/Monitors";

/** Live Workspace region 3: private preview, live program and output status. */
export function OutputRegion() {
  const program = useProgramSummary();
  const { overlay, overlayClients, projector } = program.outputs;

  return (
    <Panel title="Preview & program" className="flex-1" bodyClassName="gap-4">
      <PreviewMonitor showBlocks={false} />
      <ProgramMonitor showBlocks={false} />
      <section aria-labelledby="outputs-heading" className="mt-auto">
        <h3 id="outputs-heading" className="text-sm font-bold text-fg">
          Outputs
        </h3>
        <ul className="mt-2 flex flex-col gap-2 text-sm">
          <li className="flex items-center justify-between gap-2">
            <span className="flex items-center gap-2 text-fg">
              <MonitorUp aria-hidden className="size-4 text-fg-muted" /> OBS overlay
            </span>
            <Badge tone={overlay === "running" ? "discovery" : overlay === "error" ? "warning" : "neutral"}>
              {overlay === "running" ? `Running · ${overlayClients}` : overlay === "error" ? "Problem" : "Off"}
            </Badge>
          </li>
          <li className="flex items-center justify-between gap-2">
            <span className="flex items-center gap-2 text-fg">
              <Projector aria-hidden className="size-4 text-fg-muted" /> Projector window
            </span>
            <Badge>{projector === "open" ? "Open" : "Closed"}</Badge>
          </li>
        </ul>
        <Link href="/presentation" className="mt-3 inline-block text-sm font-bold text-accent-fg underline-offset-4 hover:underline">
          Set up outputs and style
        </Link>
      </section>
    </Panel>
  );
}
