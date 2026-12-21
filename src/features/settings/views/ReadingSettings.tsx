"use client";

import { Type } from "lucide-react";
import { SegmentedControl } from "@/core/components/SegmentedControl";
import type { ReadingPreferences } from "../models/preferences";
import { useReadingPreferences } from "../viewmodels/useReadingPreferences";

const SIZES = [
  { value: "s", label: "S" },
  { value: "m", label: "M" },
  { value: "l", label: "L" },
  { value: "xl", label: "XL" },
] as const;
const WIDTHS = [
  { value: "narrow", label: "Narrow" },
  { value: "normal", label: "Normal" },
  { value: "wide", label: "Wide" },
] as const;
const SPACINGS = [
  { value: "compact", label: "Tight" },
  { value: "normal", label: "Normal" },
  { value: "relaxed", label: "Loose" },
] as const;

/** Collapsible reader display settings (text size, width, line spacing). */
export function ReadingSettings() {
  const [prefs, update] = useReadingPreferences();
  return (
    <details className="group rounded-control border border-line bg-surface">
      <summary className="flex min-h-10 cursor-pointer list-none items-center gap-2 px-3 text-sm font-bold text-fg">
        <Type aria-hidden className="size-4 text-accent-fg" />
        Reading settings
      </summary>
      <div className="flex flex-wrap gap-x-5 gap-y-3 border-t border-line px-3 py-3">
        <SegmentedControl<ReadingPreferences["size"]>
          label="Text size"
          options={SIZES}
          value={prefs.size}
          onChange={(size) => update({ size })}
        />
        <SegmentedControl<ReadingPreferences["width"]>
          label="Width"
          options={WIDTHS}
          value={prefs.width}
          onChange={(width) => update({ width })}
        />
        <SegmentedControl<ReadingPreferences["spacing"]>
          label="Line spacing"
          options={SPACINGS}
          value={prefs.spacing}
          onChange={(spacing) => update({ spacing })}
        />
      </div>
    </details>
  );
}
