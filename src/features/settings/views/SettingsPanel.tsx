import { forwardRef, type ReactNode } from "react";
import { Badge } from "@/core/components/Badge";
import { Notice } from "@/core/components/Notice";
import type { SettingsCategory } from "../models/settingsCategories";

export function PlannedBadge({ phase }: { phase: number }) {
  return <Badge tone="warning">{`Coming in Phase ${phase}`}</Badge>;
}

export interface SettingsPanelProps {
  category: SettingsCategory;
  children: ReactNode;
}

/**
 * One Settings category. The heading is focusable so the compact
 * list → detail flow can move focus to it.
 */
export const SettingsPanel = forwardRef<HTMLHeadingElement, SettingsPanelProps>(function SettingsPanel(
  { category, children },
  headingRef,
) {
  const Icon = category.icon;
  const headingId = `settings-${category.id}-heading`;
  return (
    <section aria-labelledby={headingId} className="flex min-w-0 flex-col gap-5">
      <header className="flex items-start gap-3">
        <span className="flex size-11 shrink-0 items-center justify-center rounded-button bg-accent-soft text-accent-fg">
          <Icon aria-hidden className="size-5" />
        </span>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <h2 id={headingId} ref={headingRef} tabIndex={-1} className="text-xl font-extrabold text-fg outline-none">
              {category.label}
            </h2>
            {category.plannedPhase ? <PlannedBadge phase={category.plannedPhase} /> : null}
          </div>
          <p className="mt-0.5 text-sm text-fg-muted">{category.description}</p>
        </div>
      </header>
      {category.plannedPhase ? (
        <Notice tone="info" title="Preview of what's coming">
          These controls show what this section will offer. They are disabled and do nothing yet — nothing is captured,
          downloaded or sent.
        </Notice>
      ) : null}
      {children}
    </section>
  );
});
