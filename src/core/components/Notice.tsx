import type { ReactNode } from "react";
import { AlertTriangle, Info, ShieldCheck, type LucideIcon } from "lucide-react";
import { cn } from "@/core/utils/cn";

export type NoticeTone = "info" | "warning" | "privacy";

const TONES: Record<NoticeTone, { className: string; icon: LucideIcon }> = {
  info: { className: "bg-accent-soft text-fg", icon: Info },
  warning: { className: "bg-warning-soft text-fg", icon: AlertTriangle },
  privacy: { className: "bg-sunken text-fg", icon: ShieldCheck },
};

export interface NoticeProps {
  tone?: NoticeTone;
  title?: string;
  className?: string;
  children: ReactNode;
}

/** Inline, non-modal message. Never used to interrupt the operator. */
export function Notice({ tone = "info", title, className, children }: NoticeProps) {
  const { className: toneClass, icon: Icon } = TONES[tone];
  return (
    <div className={cn("flex gap-3 rounded-control px-3.5 py-3 text-sm", toneClass, className)}>
      <Icon
        aria-hidden
        className={cn("mt-0.5 size-4 shrink-0", tone === "warning" ? "text-warning-fg" : "text-accent-fg")}
      />
      <div className="min-w-0">
        {title ? <p className="font-bold">{title}</p> : null}
        <div className={cn(title && "mt-0.5", "text-fg-muted")}>{children}</div>
      </div>
    </div>
  );
}
