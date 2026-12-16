"use client";

import Link from "next/link";
import { ChevronLeft, ChevronRight, EyeOff, Lock, MonitorUp, Projector, Send } from "lucide-react";
import { Badge } from "@/core/components/Badge";
import { Button, IconButton } from "@/core/components/Button";
import { Panel } from "@/core/components/Panel";
import { useProgramSummary } from "@/features/presentation/viewmodels/useProgramSummary";

const NOTHING_IN_PREVIEW = "Nothing in preview";

export function OutputRegion() {
  const program = useProgramSummary();
  const onAir = program.visibility === "visible";

  return (
    <Panel title="Preview & program" className="flex-1" bodyClassName="gap-4">
      <section aria-labelledby="preview-heading" className="rounded-control border border-line bg-sunken p-3">
        <div className="flex items-center justify-between gap-2">
          <h3 id="preview-heading" className="text-sm font-bold text-fg">
            Preview
          </h3>
          <Badge tone="accent">Private</Badge>
        </div>
        <p className="mt-6 mb-5 text-center text-sm text-fg-muted">
          {NOTHING_IN_PREVIEW}. Choose a suggestion or search to prepare content.
        </p>
      </section>

      <section
        aria-labelledby="program-heading"
        className="rounded-control border-2 border-line-strong bg-stage p-3 text-on-stage"
      >
        <div className="flex items-center justify-between gap-2">
          <h3 id="program-heading" className="text-sm font-bold">
            Program
          </h3>
          {onAir ? (
            <Badge tone="live" dot>
              On air
            </Badge>
          ) : (
            <span className="inline-flex items-center gap-1.5 rounded-full bg-white/10 px-2.5 py-0.5 text-xs font-bold uppercase tracking-wide">
              <EyeOff aria-hidden className="size-3.5" />
              Blank
            </span>
          )}
        </div>
        <p className="mt-6 mb-5 text-center text-sm text-on-stage-muted">
          {onAir ? program.label : "The audience sees nothing."}
        </p>
      </section>

      <div className="flex flex-wrap items-center gap-2">
        <Button variant="live" icon={Send} disabled title={NOTHING_IN_PREVIEW} className="flex-1">
          Go live
        </Button>
        <IconButton icon={ChevronLeft} label="Previous line or verse" variant="secondary" disabled />
        <IconButton icon={ChevronRight} label="Next line or verse" variant="secondary" disabled />
        <IconButton icon={Lock} label="Lock output" variant="secondary" disabled />
        <IconButton icon={EyeOff} label="Blank output" variant="secondary" disabled={!onAir} />
      </div>

      <section aria-labelledby="outputs-heading" className="mt-auto">
        <h3 id="outputs-heading" className="text-sm font-bold text-fg">
          Outputs
        </h3>
        <ul className="mt-2 flex flex-col gap-2 text-sm">
          <li className="flex items-center justify-between gap-2">
            <span className="flex items-center gap-2 text-fg">
              <MonitorUp aria-hidden className="size-4 text-fg-muted" /> OBS overlay
            </span>
            <Badge>{program.outputs.overlay === "running" ? "Running" : "Off"}</Badge>
          </li>
          <li className="flex items-center justify-between gap-2">
            <span className="flex items-center gap-2 text-fg">
              <Projector aria-hidden className="size-4 text-fg-muted" /> Projector window
            </span>
            <Badge>{program.outputs.projector === "open" ? "Open" : "Closed"}</Badge>
          </li>
        </ul>
        <Link href="/presentation" className="mt-3 inline-block text-sm font-bold text-accent-fg underline-offset-4 hover:underline">
          Set up outputs
        </Link>
      </section>
    </Panel>
  );
}
