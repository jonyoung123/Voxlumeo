"use client";

import { useId, useRef, type ReactNode } from "react";
import { Check } from "lucide-react";
import { cn } from "@/core/utils/cn";
import { nextRovingIndex } from "./rovingFocus";

export interface ChoiceCardOption<T extends string> {
  value: T;
  label: string;
  /** Visual preview rendered above the label (decorative). */
  preview: ReactNode;
}

export interface ChoiceCardsProps<T extends string> {
  label: string;
  /** Hide the visible label (still announced), e.g. when a group title already says it. */
  hideLabel?: boolean;
  options: readonly ChoiceCardOption<T>[];
  value: T;
  onChange: (value: T) => void;
  disabled?: boolean;
  className?: string;
}

/** Large visual single-choice cards with radio-group semantics and roving focus. */
export function ChoiceCards<T extends string>({ label, hideLabel, options, value, onChange, disabled, className }: ChoiceCardsProps<T>) {
  const labelId = useId();
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const selectedIndex = Math.max(
    0,
    options.findIndex((option) => option.value === value),
  );

  return (
    <div className={cn("flex flex-col gap-2", className)}>
      <span id={labelId} className={cn("text-sm font-bold text-fg", hideLabel && "sr-only")}>
        {label}
      </span>
      <div role="radiogroup" aria-labelledby={labelId} className="grid grid-cols-3 gap-2 sm:gap-3">
        {options.map((option, index) => {
          const selected = index === selectedIndex;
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
              onClick={() => onChange(option.value)}
              onKeyDown={(event) => {
                const next = nextRovingIndex(event, index, options.length);
                if (next === null) return;
                event.preventDefault();
                refs.current[next]?.focus();
                onChange(options[next].value);
              }}
              className={cn(
                "group flex min-w-0 flex-col gap-2 rounded-card border-2 p-1.5 text-left transition-colors sm:p-2",
                "disabled:cursor-not-allowed disabled:opacity-50",
                selected ? "border-accent bg-accent-soft" : "border-line bg-surface hover:border-line-strong",
              )}
            >
              <span aria-hidden className="block overflow-hidden rounded-[14px]">
                {option.preview}
              </span>
              <span className="flex min-w-0 items-center gap-1.5 px-1 pb-0.5 text-sm font-bold text-fg">
                <span
                  aria-hidden
                  className={cn(
                    "flex size-4 shrink-0 items-center justify-center rounded-full border",
                    selected ? "border-accent bg-accent text-on-accent" : "border-line-strong",
                  )}
                >
                  {selected ? <Check className="size-3" strokeWidth={3} /> : null}
                </span>
                <span className="truncate">{option.label}</span>
              </span>
            </button>
          );
        })}
      </div>
    </div>
  );
}
