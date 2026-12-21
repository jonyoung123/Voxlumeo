"use client";

import { useState } from "react";
import { Check, Copy, Download, ExternalLink, Network, Play, RefreshCw, Square, Wrench } from "lucide-react";
import { copyText } from "@/core/utils/clipboard";
import { notify } from "../viewmodels/presentationStore";
import { Badge } from "@/core/components/Badge";
import { Button } from "@/core/components/Button";
import { Select } from "@/core/components/FormControls";
import { Notice } from "@/core/components/Notice";
import { Panel } from "@/core/components/Panel";
import { NDI_RESOLUTIONS, NDI_TRADEMARK, ndiResolutionSchema } from "../models/ndi";
import { useNdiOutput } from "../viewmodels/useNdiOutput";

export const NDI_STEPS = [
  "On this computer: install the free NDI runtime (Get the NDI runtime below), then press Check again.",
  "Start NDI output here. Leave Voxlumeo open; the source exists only while it is sending.",
  "Connect both computers to the same network (the same Wi-Fi or a cable to the same router; not a guest network).",
  "On the OBS computer: install the NDI runtime and the DistroAV plugin, then restart OBS. If Sources › + lists “NDI Source”, both are working.",
  "In OBS: Sources › + › NDI Source, and pick the name shown below. Put it above your camera.",
  "vMix: Add Input › NDI and pick the same name. Wirecast and Tricaster work the same way.",
];

function CopyRow({ label, value }: { label: string; value: string }) {
  const [copied, setCopied] = useState<"yes" | "no" | null>(null);
  return (
    <div className="flex flex-wrap items-center gap-2">
      <span className="text-xs font-bold text-fg-muted">{label}</span>
      {/* Selectable, so it can always be copied by hand. */}
      <code className="rounded-control bg-sunken px-2 py-1 text-sm text-fg select-all">{value}</code>
      <Button
        size="sm"
        variant="ghost"
        icon={copied === "yes" ? Check : Copy}
        aria-label={`Copy ${label.toLowerCase()}`}
        onClick={async () => {
          const ok = await copyText(value);
          setCopied(ok ? "yes" : "no");
          if (ok) notify(`Copied: ${value}`);
          window.setTimeout(() => setCopied(null), 2_000);
        }}
      >
        {copied === "yes" ? "Copied" : "Copy"}
      </Button>
      {copied === "no" ? (
        <span role="status" className="text-xs text-warning-fg">
          Couldn&apos;t copy. Click the text to select it, then press ⌘C.
        </span>
      ) : null}
    </div>
  );
}

export const NDI_TROUBLESHOOTING = [
  "Check OBS can use NDI: Sources › + should list “NDI Source”. If it doesn't, or OBS warned about the NDI runtime when it started, install the NDI runtime on that computer and restart OBS.",
  "Check the computers can reach each other: on a Windows OBS computer open PowerShell and run  Test-NetConnection <this computer's address> -Port 5961  (shown above). “TcpTestSucceeded : True” means the network is fine. On a Mac, use Terminal:  nc -vz <address> 5961.",
  "Same network: both addresses should start the same way (for example 192.168.0.x). Guest Wi-Fi and “client isolation” hide computers from each other; a network cable is the most reliable.",
  "OBS on a Mac: on that Mac, System Settings › Privacy & Security › Local Network must allow OBS (and NDI Video Monitor). Without it macOS hides every NDI source from them. Quit and reopen OBS after turning it on.",
  "A blank picture can be right: when nothing is live, Voxlumeo sends a transparent frame. Take a verse live to test, and check this panel shows “Sending · 1 receiver” while the other computer is watching.",
  "Windows: set the network to Private (Settings › Network & Internet › your connection) and allow OBS through Windows Defender Firewall on private networks.",
  "Still not listed: install NDI Tools (a separate free download, below) on the OBS computer. Open NDI Access Manager › Remote Sources, add this computer's address, save and restart OBS. NDI Studio Monitor (NDI Video Monitor on a Mac) in the same download shows whether that computer can see Voxlumeo at all.",
  "On this Mac: System Settings › Privacy & Security › Local Network should allow Voxlumeo. While running from a terminal or code editor during development, that app is the one listed, and macOS may not ask at all.",
];

function LinkButton({ onClick, children }: { onClick: () => void; children: React.ReactNode }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="inline-flex items-center gap-1 font-bold text-accent-fg underline underline-offset-2"
    >
      {children}
      <ExternalLink aria-hidden className="size-3" />
    </button>
  );
}

export function NdiPanel() {
  const ndi = useNdiOutput();
  const { status } = ndi;

  return (
    <Panel
      title="NDI® output"
      description="Optional. Sends the approved program as a transparent video source on your local network."
      actions={
        <Badge tone={ndi.running ? "discovery" : "neutral"} icon={Network}>
          {ndi.running ? `Sending · ${ndi.receivers} ${ndi.receivers === 1 ? "receiver" : "receivers"}` : "Off"}
        </Badge>
      }
      bodyClassName="gap-4"
    >
      {!ndi.desktop ? <Notice>NDI output runs in the Voxlumeo desktop app.</Notice> : null}

      {ndi.desktop && status && !status.runtimeFound ? (
        <Notice tone="warning" title="NDI runtime not found">
          {status.runtimeMessage ?? "Install NDI Tools to use NDI output."} It is free from NDI and is not bundled with Voxlumeo.
          <span className="mt-2 flex flex-wrap gap-2">
            <Button size="sm" icon={Download} onClick={() => ndi.openPage("download")}>
              Get the NDI runtime
            </Button>
            <Button size="sm" variant="ghost" icon={RefreshCw} onClick={ndi.recheck}>
              Check again
            </Button>
          </span>
        </Notice>
      ) : null}

      {ndi.error ? <Notice tone="warning">{ndi.error}</Notice> : null}

      <Notice tone="privacy">
        While it is on, devices on your network can find and show this source. It carries only what you take live, never previews,
        transcripts or suggestions. It uses the OBS overlay style.
      </Notice>

      <div className="flex flex-wrap items-center gap-2">
        {ndi.running ? (
          <Button icon={Square} disabled={ndi.busy} onClick={() => void ndi.stop()}>
            Stop NDI output
          </Button>
        ) : (
          <Button variant="primary" icon={Play} disabled={!ndi.desktop || !ndi.runtimeFound || ndi.busy} onClick={() => void ndi.start()}>
            Start NDI output
          </Button>
        )}
        {status?.runtimeVersion ? <span className="text-xs text-fg-muted">Runtime: {status.runtimeVersion}</span> : null}
      </div>

      {ndi.running && status ? (
        <div className="flex flex-col gap-2 rounded-control border border-line p-3" role="group" aria-label="Find it on the other computer">
          <p className="text-sm font-bold text-fg">Find it on the other computer</p>
          {status.networkName ? <CopyRow label="Source name" value={status.networkName} /> : null}
          {status.addresses.map((address) => (
            <CopyRow key={address} label="This computer's address" value={address} />
          ))}
          <p className="text-xs text-fg-muted">
            {ndi.receivers > 0
              ? "Connected: a receiver is showing this source."
              : "No receiver is connected yet. If the other computer doesn't list the source, see “Not showing up?” below."}
          </p>
        </div>
      ) : null}

      <div className="flex flex-wrap items-end gap-2">
        <label className="flex min-w-48 flex-1 flex-col gap-1 text-sm font-bold text-fg">
          Source name
          <input
            value={ndi.sourceName}
            maxLength={48}
            onChange={(e) => ndi.setSourceName(e.target.value)}
            aria-invalid={!ndi.nameValid}
            disabled={!ndi.desktop}
            className="min-h-10 min-w-0 rounded-control border border-line-strong bg-surface px-3 text-sm font-normal text-fg"
          />
        </label>
        <Button disabled={!ndi.desktop || !ndi.nameValid || !ndi.nameDirty || ndi.busy} onClick={() => void ndi.saveName()}>
          Save name
        </Button>
      </div>
      {!ndi.nameValid ? <p className="text-xs text-warning-fg">Use 1–48 letters, digits, spaces, dots, dashes or underscores.</p> : null}

      <label className="flex flex-col gap-1 text-sm font-bold text-fg">
        Frame size
        <Select
          disabled={!ndi.desktop || ndi.busy}
          value={ndi.resolution}
          onChange={(e) => {
            const parsed = ndiResolutionSchema.safeParse(e.target.value);
            if (parsed.success) void ndi.setResolution(parsed.data);
          }}
          options={NDI_RESOLUTIONS.map((r) => ({ value: r.value, label: r.label }))}
        />
        <span className="text-xs font-normal text-fg-muted">
          Match your production canvas. Frames are sent only when the program changes, plus once a second to keep receivers in sync.
        </span>
      </label>

      <details className="rounded-control border border-line" open={!ndi.running}>
        <summary className="flex min-h-10 cursor-pointer items-center px-3 text-sm font-bold text-fg">Add it to vMix or OBS</summary>
        <ol className="list-decimal border-t border-line py-3 pr-3 pl-8 text-sm text-fg-muted">
          {NDI_STEPS.map((step) => (
            <li key={step} className="py-0.5">
              {step}
            </li>
          ))}
        </ol>
      </details>

      <details className="rounded-control border border-line">
        <summary className="flex min-h-10 cursor-pointer items-center px-3 text-sm font-bold text-fg">
          Not showing up on the other computer?
        </summary>
        <ul className="list-disc border-t border-line py-3 pr-3 pl-8 text-sm text-fg-muted">
          {NDI_TROUBLESHOOTING.map((tip) => (
            <li key={tip} className="py-0.5">
              {tip}
            </li>
          ))}
        </ul>
        <div className="flex flex-wrap items-center gap-2 border-t border-line px-3 py-2">
          <Button size="sm" icon={Wrench} onClick={() => ndi.openPage("tools")}>
            Get NDI Tools (Access Manager, Studio Monitor)
          </Button>
          <span className="text-xs text-fg-muted">Install it on the OBS computer.</span>
        </div>
        <p className="border-t border-line px-3 py-2 text-xs text-fg-muted">
          NDI finds sources with mDNS (UDP 5353) and connects on TCP 5960 and up. A firewall between the computers must allow these.
        </p>
      </details>

      <p className="text-xs text-fg-muted">
        {NDI_TRADEMARK} <LinkButton onClick={() => ndi.openPage("home")}>ndi.video</LinkButton>
      </p>
    </Panel>
  );
}
