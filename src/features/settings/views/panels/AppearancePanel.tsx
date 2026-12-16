"use client";

import { LayoutDashboard, Smartphone, WandSparkles } from "lucide-react";
import { Badge } from "@/core/components/Badge";
import { ChoiceCards, type ChoiceCardOption } from "@/core/components/ChoiceCards";
import { SegmentedControl, type SegmentedOption } from "@/core/components/SegmentedControl";
import { SettingGroup, SettingRow } from "@/core/components/SettingRow";
import { cn } from "@/core/utils/cn";
import type { LayoutPreference, MotionPreference, TextScalePreference, ThemePreference } from "../../models/preferences";
import { useAppearanceSettings } from "../../viewmodels/useAppearanceSettings";

/** A miniature operator window drawn with the real tokens of one theme. */
function MiniWindow({ scope, className }: { scope: "light" | "dark"; className?: string }) {
  return (
    <span className={cn(scope === "light" ? "vx-scope-light" : "vx-scope-dark", "flex h-full bg-canvas", className)}>
      <span className="flex w-1/4 flex-col gap-1 border-r border-line bg-surface p-1.5">
        <span className="h-1.5 w-3/4 rounded-full bg-accent" />
        <span className="h-1 w-full rounded-full bg-line-strong" />
        <span className="h-1 w-full rounded-full bg-line-strong" />
        <span className="h-1 w-2/3 rounded-full bg-line-strong" />
      </span>
      <span className="flex flex-1 flex-col gap-1.5 p-1.5">
        <span className="h-1.5 w-1/2 rounded-full bg-fg" />
        <span className="flex flex-1 gap-1.5">
          <span className="flex-1 rounded-md border border-line bg-surface p-1">
            <span className="block h-1 w-2/3 rounded-full bg-discovery" />
          </span>
          <span className="flex-1 rounded-md bg-stage p-1">
            <span className="block h-1 w-1/2 rounded-full bg-on-stage" />
          </span>
        </span>
      </span>
    </span>
  );
}

const THEME_CHOICES: readonly ChoiceCardOption<ThemePreference>[] = [
  { value: "system", label: "System", preview: <span className="flex h-16 sm:h-20"><MiniWindow scope="light" className="w-1/2 overflow-hidden" /><MiniWindow scope="dark" className="w-1/2 overflow-hidden" /></span> },
  { value: "light", label: "Light", preview: <MiniWindow scope="light" className="h-16 sm:h-20" /> },
  { value: "dark", label: "Dark", preview: <MiniWindow scope="dark" className="h-16 sm:h-20" /> },
];

const TEXT_CHOICES: readonly ChoiceCardOption<TextScalePreference>[] = [
  { value: "default", label: "Default", preview: <TextSample size="text-base" /> },
  { value: "large", label: "Large", preview: <TextSample size="text-xl" /> },
  { value: "larger", label: "Larger", preview: <TextSample size="text-2xl" /> },
];

function TextSample({ size }: { size: string }) {
  return <span className={cn("flex h-14 items-center justify-center bg-sunken font-serif font-bold text-fg", size)}>Aa</span>;
}

const LAYOUT_CHOICES = [
  { value: "auto", label: "Auto", icon: WandSparkles, description: "Desktop layout on wide windows, compact on narrow ones" },
  { value: "desktop", label: "Desktop", icon: LayoutDashboard, description: "Always use the desktop layout (icon rail on very narrow windows)" },
  { value: "mobile", label: "Compact", icon: Smartphone, description: "Always use the compact, mobile-style layout" },
] as const satisfies readonly SegmentedOption<LayoutPreference>[];

const MOTION_CHOICES = [
  { value: "system", label: "Follow system" },
  { value: "reduce", label: "Reduce motion" },
] as const satisfies readonly SegmentedOption<MotionPreference>[];

/** Uses the real tokens and type scale, so it reflects theme and text size as you change them. */
function LivePreview() {
  return (
    <div className="flex flex-col gap-3 rounded-card border border-line bg-canvas p-3 sm:p-4" aria-label="Preview" role="group">
      <div className="flex items-center justify-between gap-2">
        <span className="text-xs font-bold uppercase tracking-wide text-fg-muted">Preview</span>
        <Badge>Sample — not a real suggestion</Badge>
      </div>
      <div className="grid gap-3 @xl:grid-cols-2">
        <article className="flex flex-col gap-2 rounded-card border border-line bg-surface p-3 shadow-card">
          <div className="flex flex-wrap items-center gap-1.5">
            <Badge tone="accent">Scripture</Badge>
            <Badge tone="discovery">Exact quote</Badge>
          </div>
          <p className="font-bold text-fg">John 3:16 · WEB</p>
          <p className="font-serif text-sm text-fg-muted">
            “For God so loved the world, that he gave his one and only Son, that whoever believes in him should not
            perish, but have eternal life.”
          </p>
        </article>
        <div className="flex flex-col justify-end gap-1 rounded-card border border-line bg-stage p-3">
          <span className="text-xs font-bold uppercase tracking-wide text-on-stage-muted">Program</span>
          <p className="font-serif text-on-stage">For God so loved the world…</p>
          <p className="text-xs font-bold text-stage-accent">John 3:16 · World English Bible</p>
        </div>
      </div>
    </div>
  );
}

export function AppearancePanel() {
  const vm = useAppearanceSettings();
  return (
    <div className="@container flex flex-col gap-5">
      <SettingGroup title="Theme">
        <ChoiceCards label="Theme" hideLabel options={THEME_CHOICES} value={vm.theme} onChange={vm.setTheme} disabled={!vm.ready} />
      </SettingGroup>

      <SettingGroup title="Reading comfort">
        <div className="pb-4">
          <ChoiceCards label="Text size" options={TEXT_CHOICES} value={vm.textScale} onChange={vm.setTextScale} disabled={!vm.ready} />
        </div>
        <div className="pt-4">
          <LivePreview />
        </div>
      </SettingGroup>

      <SettingGroup title="Layout & motion">
        <SettingRow label="Layout" description="Compact uses bottom tabs, like a phone. Auto switches at about 1024 px." stacked>
          <SegmentedControl label="Layout" hideLabel options={LAYOUT_CHOICES} value={vm.layout} onChange={vm.setLayout} disabled={!vm.ready} />
        </SettingRow>
        <SettingRow label="Motion" description="Reduce motion turns off transitions in the operator window." stacked>
          <SegmentedControl label="Motion" hideLabel options={MOTION_CHOICES} value={vm.motion} onChange={vm.setMotion} disabled={!vm.ready} />
        </SettingRow>
      </SettingGroup>
    </div>
  );
}
