import { useId, type ReactNode } from "react";
import { cn } from "@/core/utils/cn";

export interface SettingRowProps {
  label: ReactNode;
  description?: ReactNode;
  /** id of the labelled control, so the visible label names it. */
  htmlFor?: string;
  labelId?: string;
  badge?: ReactNode;
  /** Put the control below the text instead of beside it (wide controls). */
  stacked?: boolean;
  className?: string;
  children?: ReactNode;
}

/**
 * One setting: label + description on the left, control on the right.
 * Stacks automatically when its container is narrow.
 */
export function SettingRow({ label, description, htmlFor, labelId, badge, stacked, className, children }: SettingRowProps) {
  const Label = htmlFor ? "label" : "p";
  return (
    <div
      className={cn(
        "flex flex-col gap-3 py-4 first:pt-0 last:pb-0",
        !stacked && "@lg:flex-row @lg:items-center @lg:justify-between @lg:gap-6",
        className,
      )}
    >
      <div className="min-w-0 @lg:max-w-[60%]">
        <div className="flex flex-wrap items-center gap-2">
          <Label id={labelId} htmlFor={htmlFor} className="text-sm font-bold text-fg">
            {label}
          </Label>
          {badge}
        </div>
        {description ? <div className="mt-0.5 text-sm text-fg-muted">{description}</div> : null}
      </div>
      {children ? <div className={cn("min-w-0", !stacked && "@lg:shrink-0")}>{children}</div> : null}
    </div>
  );
}

/** Groups rows inside a bordered card with hairline dividers. */
export function SettingGroup({ title, children, className }: { title?: string; children: ReactNode; className?: string }) {
  const headingId = useId();
  return (
    <section className={cn("flex flex-col gap-2", className)} aria-labelledby={title ? headingId : undefined}>
      {title ? (
        <h3 id={headingId} className="px-1 text-xs font-bold uppercase tracking-wide text-fg-muted">
          {title}
        </h3>
      ) : null}
      <div className="@container divide-y divide-line rounded-card border border-line bg-surface px-4 py-4 shadow-card sm:px-5">
        {children}
      </div>
    </section>
  );
}
