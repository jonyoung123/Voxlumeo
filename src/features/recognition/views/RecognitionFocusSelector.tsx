"use client";

import { Sparkles } from "lucide-react";
import { cn } from "@/core/utils/cn";
import { CONTENT_TYPES, CONTENT_TYPE_META, describeFocus, isAutoFocus } from "../models/contentType";
import { useRecognitionFocus } from "../viewmodels/useRecognitionFocus";

const chip =
  "inline-flex min-h-9 items-center gap-1.5 rounded-full border px-3 text-sm font-bold transition-colors disabled:cursor-not-allowed disabled:opacity-50";

/** Explicit recognition focus control (Auto or any combination of types). */
export function RecognitionFocusSelector({ disabled }: { disabled?: boolean }) {
  const { focus, toggle, setAuto } = useRecognitionFocus();
  const auto = isAutoFocus(focus);

  return (
    <fieldset className="flex min-w-0 flex-col gap-2" disabled={disabled}>
      <legend className="mb-2 text-sm font-bold text-fg">Recognition focus</legend>
      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          aria-pressed={auto}
          onClick={setAuto}
          className={cn(
            chip,
            auto ? "border-accent bg-accent text-on-accent" : "border-line-strong bg-surface text-fg hover:bg-sunken",
          )}
        >
          <Sparkles aria-hidden className="size-4" />
          Auto
        </button>
        {CONTENT_TYPES.map((type) => {
          const { label, icon: Icon } = CONTENT_TYPE_META[type];
          const on = focus.enabled.includes(type);
          const isLastEnabled = on && focus.enabled.length === 1;
          return (
            <button
              key={type}
              type="button"
              aria-pressed={on}
              aria-disabled={isLastEnabled || undefined}
              title={isLastEnabled ? "At least one content type must stay enabled" : undefined}
              onClick={() => toggle(type)}
              className={cn(
                chip,
                on ? "border-accent bg-accent-soft text-accent-fg" : "border-line-strong bg-surface text-fg-muted hover:text-fg",
              )}
            >
              <Icon aria-hidden className="size-4" />
              {label}
            </button>
          );
        })}
      </div>
      <p className="text-xs text-fg-muted" aria-live="polite">
        {describeFocus(focus)}
      </p>
    </fieldset>
  );
}
