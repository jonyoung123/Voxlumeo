import Link from "next/link";
import { CircleHelp, type LucideIcon } from "lucide-react";
import { Notice } from "./Notice";
import { PageHeader } from "./PageHeader";

export interface PlannedCapability {
  title: string;
  description: string;
  icon: LucideIcon;
}

export interface PlannedWorkspaceProps {
  title: string;
  description: string;
  capabilities: readonly PlannedCapability[];
  note?: string;
  /** Link to the matching step-by-step guide, e.g. "/guide#bible". */
  guideHref?: string;
}

/**
 * Honest placeholder for a workspace whose features land in a later build.
 * It describes what is coming; it never renders fake results or controls.
 */
export function PlannedWorkspace({ title, description, capabilities, note, guideHref }: PlannedWorkspaceProps) {
  return (
    <div className="flex flex-col gap-5">
      <PageHeader title={title} description={description} actions={guideHref ? <GuideLink href={guideHref} /> : undefined} />
      <Notice title="Not available in this build yet">
        {note ?? "This workspace is part of Voxlumeo's plan and will be enabled in an upcoming build."}
      </Notice>
      <ul className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
        {capabilities.map(({ title: capTitle, description: capDescription, icon: Icon }) => (
          <li key={capTitle} className="rounded-card border border-line bg-surface p-4 shadow-card">
            <Icon aria-hidden className="size-5 text-accent-fg" />
            <p className="mt-2 font-bold text-fg">{capTitle}</p>
            <p className="mt-1 text-sm text-fg-muted">{capDescription}</p>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** "How to use" link to a step-by-step guide. */
export function GuideLink({ href }: { href: string }) {
  return (
    <Link
      href={href}
      className="inline-flex min-h-10 items-center gap-2 rounded-button border border-line-strong bg-surface px-4 text-sm font-bold text-fg hover:bg-sunken"
    >
      <CircleHelp aria-hidden className="size-4 text-accent-fg" />
      How to use
    </Link>
  );
}
