import type { ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import { cn } from "@/core/utils/cn";

export interface EmptyStateProps {
  icon: LucideIcon;
  title: string;
  children?: ReactNode;
  action?: ReactNode;
  className?: string;
}

export function EmptyState({ icon: Icon, title, children, action, className }: EmptyStateProps) {
  return (
    <div
      className={cn(
        "flex flex-1 flex-col items-center justify-center gap-3 rounded-card border border-dashed border-line-strong px-5 py-8 text-center",
        className,
      )}
    >
      <span className="flex size-11 items-center justify-center rounded-full bg-accent-soft text-accent-fg">
        <Icon aria-hidden className="size-5" />
      </span>
      <p className="font-bold text-fg">{title}</p>
      {children ? <div className="max-w-prose text-sm text-fg-muted">{children}</div> : null}
      {action}
    </div>
  );
}
