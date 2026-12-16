import { useId, type ReactNode } from "react";
import { cn } from "@/core/utils/cn";

export interface PanelProps {
  title: string;
  /** Visually hide the heading but keep it for assistive technology. */
  hideTitle?: boolean;
  description?: ReactNode;
  actions?: ReactNode;
  className?: string;
  bodyClassName?: string;
  children: ReactNode;
}

/** A labelled region card. Used for workspace regions and settings sections. */
export function Panel({ title, hideTitle, description, actions, className, bodyClassName, children }: PanelProps) {
  const headingId = useId();
  return (
    <section
      aria-labelledby={headingId}
      className={cn("flex min-w-0 flex-col rounded-card border border-line bg-surface shadow-card", className)}
    >
      <header
        className={cn(
          "flex flex-wrap items-start justify-between gap-x-3 gap-y-2 px-4 pt-4 sm:px-5",
          hideTitle && !actions && !description && "sr-only",
        )}
      >
        <div className="min-w-0">
          <h2 id={headingId} className={cn("text-base font-bold text-fg", hideTitle && "sr-only")}>
            {title}
          </h2>
          {description ? <p className="mt-0.5 text-sm text-fg-muted">{description}</p> : null}
        </div>
        {actions ? <div className="flex flex-wrap items-center gap-2">{actions}</div> : null}
      </header>
      <div className={cn("flex min-h-0 flex-1 flex-col p-4 sm:p-5", bodyClassName)}>{children}</div>
    </section>
  );
}
