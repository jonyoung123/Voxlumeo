import type { ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import { cn } from "@/core/utils/cn";

export type BadgeTone = "neutral" | "accent" | "discovery" | "live" | "warning";

const TONES: Record<BadgeTone, string> = {
  neutral: "bg-sunken text-fg-muted",
  accent: "bg-accent-soft text-accent-fg",
  discovery: "bg-discovery text-on-discovery",
  live: "bg-live text-on-live",
  warning: "bg-warning-soft text-warning-fg",
};

export interface BadgeProps {
  tone?: BadgeTone;
  icon?: LucideIcon;
  /** Small status dot. Colour is never the only cue — always pair with text. */
  dot?: boolean;
  className?: string;
  children: ReactNode;
}

export function Badge({ tone = "neutral", icon: Icon, dot, className, children }: BadgeProps) {
  return (
    <span
      className={cn(
        "inline-flex max-w-full items-center gap-1.5 rounded-full px-2.5 py-0.5 text-xs font-bold uppercase tracking-wide",
        TONES[tone],
        className,
      )}
    >
      {dot ? <span aria-hidden className="size-1.5 shrink-0 rounded-full bg-current" /> : null}
      {Icon ? <Icon aria-hidden className="size-3.5 shrink-0" /> : null}
      <span className="truncate">{children}</span>
    </span>
  );
}
