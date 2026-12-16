"use client";

import { useId, useRef } from "react";
import type { LucideIcon } from "lucide-react";
import { cn } from "@/core/utils/cn";
import { nextRovingIndex } from "./rovingFocus";

export interface SegmentedOption<T extends string> {
  value: T;
  label: string;
  icon?: LucideIcon;
  description?: string;
}

export interface SegmentedControlProps<T extends string> {
  label: string;
  /** Hide the visible group label (it is still announced). */
  hideLabel?: boolean;
  options: readonly SegmentedOption<T>[];
  value: T;
  onChange: (value: T) => void;
  disabled?: boolean;
  className?: string;
}

/** Single-choice control with radio-group semantics and roving focus. */
export function SegmentedControl<T extends string>({
  label,
  hideLabel,
  options,
  value,
  onChange,
  disabled,
  className,
}: SegmentedControlProps<T>) {
  const labelId = useId();
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const selectedIndex = Math.max(
    0,
    options.findIndex((option) => option.value === value),
  );

  return (
    <div className={cn("flex flex-col gap-1.5", className)}>
      <span className={cn("text-sm font-bold text-fg", hideLabel && "sr-only")} id={labelId}>
        {label}
      </span>
      <div
        role="radiogroup"
        aria-labelledby={labelId}
        aria-disabled={disabled || undefined}
        className="flex flex-wrap gap-1 rounded-button border border-line bg-sunken p-1"
      >
        {options.map((option, index) => {
          const selected = index === selectedIndex;
          const Icon = option.icon;
          return (
            <button
              key={option.value}
              ref={(el) => {
                refs.current[index] = el;
              }}
              type="button"
              role="radio"
              aria-checked={selected}
              tabIndex={selected ? 0 : -1}
              disabled={disabled}
              title={option.description}
              onClick={() => onChange(option.value)}
              onKeyDown={(event) => {
                const next = nextRovingIndex(event, index, options.length);
                if (next === null) return;
                event.preventDefault();
                refs.current[next]?.focus();
                onChange(options[next].value);
              }}
              className={cn(
                "inline-flex min-h-9 flex-1 items-center justify-center gap-1.5 rounded-[12px] px-3 text-sm font-bold transition-colors",
                "disabled:cursor-not-allowed disabled:opacity-50",
                selected ? "bg-surface text-fg shadow-card" : "text-fg-muted hover:text-fg",
              )}
            >
              {Icon ? <Icon aria-hidden className="size-4 shrink-0" /> : null}
              {option.label}
            </button>
          );
        })}
      </div>
    </div>
  );
}
