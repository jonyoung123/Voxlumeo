"use client";

import { useId, type ReactNode } from "react";
import { ChevronDown } from "lucide-react";
import { cn } from "@/core/utils/cn";

export interface DisclosureProps {
  title: string;
  /** Shown beside the title, e.g. the current passage, so a closed box still says something. */
  summary?: ReactNode;
  open: boolean;
  onToggle: (open: boolean) => void;
  children: ReactNode;
  className?: string;
}

/** A box that expands and collapses. The header is a real button (Enter/Space) with aria-expanded. */
export function Disclosure({ title, summary, open, onToggle, children, className }: DisclosureProps) {
  const id = useId();
  return (
    <section className={cn("rounded-control border border-line bg-sunken", className)}>
      <div className="flex items-center gap-2 pr-2">
        <button
          type="button"
          aria-expanded={open}
          aria-controls={`${id}-body`}
          onClick={() => onToggle(!open)}
          className="flex min-h-10 flex-1 items-center gap-2 rounded-control px-2 text-left text-sm font-bold text-fg"
        >
          <ChevronDown aria-hidden className={cn("size-4 shrink-0 text-fg-muted transition-transform motion-reduce:transition-none", !open && "-rotate-90")} />
          {title}
        </button>
        {summary ? <span className="truncate text-xs text-fg-muted">{summary}</span> : null}
      </div>
      <div id={`${id}-body`} hidden={!open} className="border-t border-line p-2">
        {open ? children : null}
      </div>
    </section>
  );
}
