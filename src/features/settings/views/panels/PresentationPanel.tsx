"use client";

import Link from "next/link";
import { ArrowRight, Copy } from "lucide-react";
import { useId } from "react";
import { Badge } from "@/core/components/Badge";
import { Button } from "@/core/components/Button";
import { TextField } from "@/core/components/FormControls";
import { Notice } from "@/core/components/Notice";
import { SettingGroup, SettingRow } from "@/core/components/SettingRow";
import { Switch } from "@/core/components/Switch";
import { NDI_TRADEMARK } from "@/features/presentation/models/ndi";
import { useNdiOutput } from "@/features/presentation/viewmodels/useNdiOutput";
import { useOverlaySetup, useProjectorSetup } from "@/features/presentation/viewmodels/useOutputSetup";

const switchRow = "py-4 first:pt-0 last:pb-0";

/** Output settings summary. Full setup, styles and the OBS guide live in Presentation. */
export function PresentationPanel() {
  const overlay = useOverlaySetup();
  const projector = useProjectorSetup();
  const ndi = useNdiOutput();
  const urlId = useId();
  const running = overlay.status?.state === "running";

  return (
    <div className="flex flex-col gap-5">
      {!overlay.desktop ? <Notice>Outputs run in the Voxlumeo desktop app.</Notice> : null}
      <SettingGroup title="Broadcast overlay (OBS)">
        <Switch
          className={switchRow}
          label="Broadcast overlay"
          description="A transparent Browser source on this computer only (127.0.0.1). Starts automatically next launch while on."
          checked={running}
          disabled={!overlay.desktop || overlay.busy}
          onChange={(on) => void (on ? overlay.start() : overlay.stop())}
        />
        {overlay.status?.issue ? <Notice tone="warning">{overlay.status.issue.message}</Notice> : null}
        <SettingRow label="Browser source URL" htmlFor={urlId} description="Paste it into OBS › Sources › Browser." stacked>
          <TextField
            id={urlId}
            readOnly
            value={overlay.status?.url ?? ""}
            placeholder="Available once the overlay is running"
            action={
              <Button icon={Copy} disabled={!overlay.status?.url} onClick={() => void overlay.copyUrl()}>
                Copy
              </Button>
            }
          />
        </SettingRow>
        <SettingRow label="Connected sources" description="Browser sources currently showing the overlay.">
          <Badge>{running ? `${overlay.status?.clients ?? 0} of ${overlay.status?.maxClients ?? 8}` : "Off"}</Badge>
        </SettingRow>
      </SettingGroup>

      <SettingGroup title="Projector">
        <SettingRow label="Audience window" description="Optional. Shows only approved content on a chosen display.">
          <Badge>{projector.status.open ? "Open" : "Closed"}</Badge>
        </SettingRow>
        <SettingRow label="Displays found" description="Open the projector from Presentation.">
          <span className="text-sm font-bold text-fg">{projector.desktop ? projector.monitors.length : "—"}</span>
        </SettingRow>
      </SettingGroup>

      <SettingGroup title="NDI® output">
        <SettingRow label="NDI source" description="Optional. A transparent source on your local network for vMix or OBS (DistroAV). Set it up in Presentation.">
          <Badge>{ndi.running ? `On · ${ndi.receivers} ${ndi.receivers === 1 ? "receiver" : "receivers"}` : "Off"}</Badge>
        </SettingRow>
        <SettingRow label="NDI runtime" description={`Free from NDI, installed separately. ${NDI_TRADEMARK}`}>
          <Badge>{!ndi.desktop ? "—" : ndi.status === null ? "Checking" : ndi.runtimeFound ? "Installed" : "Not installed"}</Badge>
        </SettingRow>
      </SettingGroup>

      <Link
        href="/presentation"
        className="inline-flex items-center gap-1.5 self-start rounded-control text-sm font-bold text-accent-fg underline-offset-4 hover:underline"
      >
        Styles, projector, NDI and the OBS guide in Presentation <ArrowRight aria-hidden className="size-4" />
      </Link>
    </div>
  );
}
