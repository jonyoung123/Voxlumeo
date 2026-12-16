"use client";

import { useState, type ReactNode } from "react";
import {
  CircleSlash,
  CloudOff,
  HardDrive,
  Mic,
  RotateCcw,
  Users,
  type LucideIcon,
} from "lucide-react";
import { Badge } from "@/core/components/Badge";
import { Button } from "@/core/components/Button";
import { Kbd } from "@/core/components/Kbd";
import { LogoLockup } from "@/core/components/Logo";
import { SettingGroup, SettingRow } from "@/core/components/SettingRow";
import { APP_TAGLINE } from "@/core/config/app";
import { NAV_ITEMS } from "@/core/config/navigation";
import { formatChord } from "@/core/keyboard/shortcuts";
import { useIsMac } from "@/core/keyboard/useIsMac";
import type { RuntimeKind } from "@/core/tauri/runtime";
import { formatBytes } from "../../models/settingsSummaries";
import { useAppearanceSettings } from "../../viewmodels/useAppearanceSettings";
import type { AboutState } from "../../viewmodels/useAboutInfo";
import { useOnboarding } from "../../viewmodels/useOnboarding";
import { PlannedBadge } from "../SettingsPanel";

function Value({ children }: { children: ReactNode }) {
  return <span className="text-sm font-bold tabular-nums text-fg">{children}</span>;
}

export function ContentPanel({ storedBytes }: { storedBytes: number | null }) {
  const { resetAppearance, ready } = useAppearanceSettings();
  const [confirming, setConfirming] = useState(false);
  const [done, setDone] = useState(false);

  return (
    <div className="flex flex-col gap-5">
      <SettingGroup title="Stored on this device">
        <SettingRow label="Display preferences" description="Theme, layout, text size, motion and whether you dismissed the welcome card.">
          <Value>{storedBytes === null ? "—" : formatBytes(storedBytes)}</Value>
        </SettingRow>
        <SettingRow label="Bundled fonts" description="Lato and Noto Serif, included with the app under the SIL Open Font License.">
          <Value>Included</Value>
        </SettingRow>
      </SettingGroup>

      <SettingGroup title="Libraries & models">
        <SettingRow label="Bible editions" description="Offline, licensed editions such as WEB, KJV and ASV." badge={<PlannedBadge phase={2} />}>
          <Value>None yet</Value>
        </SettingRow>
        <SettingRow label="Hymn & song library" description="Public-domain hymns and lyrics you import with permission." badge={<PlannedBadge phase={2} />}>
          <Value>None yet</Value>
        </SettingRow>
        <SettingRow label="Book library" description="DRM-free books you are authorised to use, indexed locally." badge={<PlannedBadge phase={2} />}>
          <Value>None yet</Value>
        </SettingRow>
        <SettingRow label="Speech models" description="Downloaded only when you choose to install one." badge={<PlannedBadge phase={5} />}>
          <Value>0 MB</Value>
        </SettingRow>
      </SettingGroup>

      <SettingGroup title="Reset">
        <SettingRow
          label="Reset display preferences"
          description="Returns theme, layout, text size and motion to their defaults."
        >
          {confirming ? (
            <div className="flex flex-wrap gap-2">
              <Button
                variant="primary"
                icon={RotateCcw}
                onClick={() => {
                  resetAppearance();
                  setConfirming(false);
                  setDone(true);
                }}
              >
                Reset now
              </Button>
              <Button variant="ghost" onClick={() => setConfirming(false)}>
                Cancel
              </Button>
            </div>
          ) : (
            <Button
              icon={RotateCcw}
              disabled={!ready}
              onClick={() => {
                setDone(false);
                setConfirming(true);
              }}
            >
              Reset…
            </Button>
          )}
        </SettingRow>
        <p role="status" className="text-sm text-fg-muted empty:hidden">
          {done ? "Display preferences were reset." : ""}
        </p>
      </SettingGroup>
    </div>
  );
}

const PLANNED_OUTPUT_SHORTCUTS = ["Take preview live", "Next line or verse", "Previous line or verse", "Blank output", "Dismiss suggestion"];

export function ShortcutsPanel() {
  const mac = useIsMac();
  return (
    <div className="flex flex-col gap-5">
      <SettingGroup title="Navigation">
        <table className="w-full text-sm">
          <caption className="sr-only">Navigation shortcuts</caption>
          <thead className="sr-only">
            <tr>
              <th scope="col">Action</th>
              <th scope="col">Keys</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-line">
            {NAV_ITEMS.map((item) => {
              const Icon = item.icon;
              return (
                <tr key={item.id}>
                  <td className="py-2.5 first:pt-0">
                    <span className="flex items-center gap-2.5 text-fg">
                      <Icon aria-hidden className="size-4 text-fg-muted" />
                      {item.shortcut.label}
                    </span>
                  </td>
                  <td className="py-2.5 text-right">
                    <Kbd keys={formatChord(item.shortcut.chord, mac)} />
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </SettingGroup>

      <SettingGroup title="Output control">
        {PLANNED_OUTPUT_SHORTCUTS.map((label) => (
          <SettingRow key={label} label={label} badge={<PlannedBadge phase={3} />}>
            <span className="text-sm text-fg-muted">Not assigned yet</span>
          </SettingRow>
        ))}
      </SettingGroup>
      <p className="px-1 text-sm text-fg-muted">
        Shortcuts that change what the audience sees will always need a deliberate key press and never fire while you type.
      </p>
    </div>
  );
}

const PRIVACY_FACTS: { icon: LucideIcon; title: string; detail: string }[] = [
  { icon: Mic, title: "Listening only after you choose Start", detail: "A visible indicator shows whenever the microphone is on." },
  { icon: HardDrive, title: "Audio and transcripts stay in memory", detail: "They are cleared when you stop listening and never written to disk." },
  { icon: CircleSlash, title: "Voxlumeo keeps no history", detail: "Nothing it heard, suggested or presented is saved." },
  { icon: CloudOff, title: "Nothing goes online without your consent", detail: "No account, no telemetry. Online music lookups ask first." },
  { icon: Users, title: "Other people may be heard", detail: "Let them know you are listening and get permission where needed." },
];

export function PrivacyPanel() {
  return (
    <div className="flex flex-col gap-5">
      <SettingGroup title="How Voxlumeo handles audio">
        <ul className="divide-y divide-line">
          {PRIVACY_FACTS.map(({ icon: Icon, title, detail }) => (
            <li key={title} className="flex gap-3 py-3.5 first:pt-0 last:pb-0">
              <span className="flex size-9 shrink-0 items-center justify-center rounded-full bg-discovery text-on-discovery">
                <Icon aria-hidden className="size-4" />
              </span>
              <div className="min-w-0">
                <p className="text-sm font-bold text-fg">{title}</p>
                <p className="text-sm text-fg-muted">{detail}</p>
              </div>
            </li>
          ))}
        </ul>
      </SettingGroup>

      <SettingGroup title="Stored on this device">
        <SettingRow label="Display preferences" description="Theme, layout, text size, motion and the welcome card." badge={<Badge tone="discovery">Stored</Badge>} />
        <SettingRow label="Recordings, transcripts, results" description="Never stored." badge={<Badge>Not stored</Badge>} />
      </SettingGroup>
    </div>
  );
}

export function AboutPanel({ runtime, about }: { runtime: RuntimeKind | null; about: AboutState }) {
  const onboarding = useOnboarding();
  const rows: [string, string][] = [
    ["Runtime", runtime === null ? "…" : runtime === "desktop" ? "Desktop app" : "Browser preview (native features unavailable)"],
  ];
  if (about.status === "ready") {
    rows.push(
      ["Version", `${about.info.version}${about.info.debug ? " (development build)" : ""}`],
      ["Platform", `${about.info.os} · ${about.info.arch}`],
      ["Tauri", about.info.tauriVersion],
    );
  }
  if (about.status === "error") rows.push(["Details", about.message]);

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-col items-start gap-3 rounded-card border border-line bg-surface p-5 shadow-card">
        <LogoLockup width={180} />
        <p className="font-bold text-fg-muted">{APP_TAGLINE}</p>
        <p className="text-sm text-fg-muted">
          Local-first audio discovery and live presentation for music, Scripture and books. The operator — never an
          uncertain match — decides what the audience sees.
        </p>
      </div>

      <SettingGroup title="This build">
        <dl className="divide-y divide-line">
          {rows.map(([term, value]) => (
            <div key={term} className="flex flex-wrap justify-between gap-x-4 gap-y-0.5 py-2.5 text-sm first:pt-0 last:pb-0">
              <dt className="text-fg-muted">{term}</dt>
              <dd className="font-bold text-fg">{value}</dd>
            </div>
          ))}
        </dl>
      </SettingGroup>

      <SettingGroup title="Brand & acknowledgements">
        <p className="text-sm text-fg-muted">
          The Voxlumeo name, logo and tagline are a proposed identity and have not been trademark-cleared. Lato and Noto
          Serif are bundled under the SIL Open Font License 1.1; icons by Lucide (ISC). Full acknowledgements are in
          THIRD_PARTY_NOTICES.md.
        </p>
      </SettingGroup>

      <div>
        <Button size="sm" onClick={onboarding.reset} disabled={onboarding.showWelcome}>
          Show welcome again
        </Button>
      </div>
    </div>
  );
}
