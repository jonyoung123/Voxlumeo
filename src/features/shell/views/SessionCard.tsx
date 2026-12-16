"use client";

import Link from "next/link";
import { ArrowRight } from "lucide-react";
import { cn } from "@/core/utils/cn";
import type { BadgeTone } from "@/core/components/Badge";
import { useShellStatus } from "../viewmodels/useShellStatus";
import { statusIcon } from "./StatusIndicators";

const ICON_TONE: Record<BadgeTone, string> = {
  neutral: "bg-sunken text-fg-muted",
  accent: "bg-accent-soft text-accent-fg",
  discovery: "bg-discovery text-on-discovery",
  live: "bg-live text-on-live",
  warning: "bg-warning-soft text-warning-fg",
};

/**
 * Sidebar summary of the shared session: microphone, program and overlay.
 * Mirrors the header status (same view model) in a roomier form; text is
 * always present, colour is secondary.
 */
export function SessionCard({ showLiveLink }: { showLiveLink: boolean }) {
  const items = useShellStatus();
  return (
    <section aria-labelledby="session-card-heading" className="rounded-card border border-line bg-canvas p-3 rail:p-1.5">
      <h2 id="session-card-heading" className="px-1 text-xs font-bold uppercase tracking-wide text-fg-muted rail:sr-only">
        Session
      </h2>
      <ul className="mt-2 flex flex-col gap-1.5 rail:mt-0 rail:items-center">
        {items.map((item) => {
          const Icon = statusIcon(item);
          return (
            <li key={item.id} title={item.description} className="flex min-w-0 items-center gap-2.5">
              <span className={cn("flex size-8 shrink-0 items-center justify-center rounded-full", ICON_TONE[item.tone])}>
                <Icon aria-hidden className="size-4" />
              </span>
              <span className="min-w-0 truncate text-sm font-bold text-fg rail:sr-only">{item.label}</span>
            </li>
          );
        })}
      </ul>
      {showLiveLink ? (
        <Link
          href="/"
          className="mt-3 flex min-h-9 items-center justify-between gap-2 rounded-button bg-surface px-3 text-sm font-bold text-accent-fg hover:bg-accent-soft rail:hidden"
        >
          Open Live Workspace
          <ArrowRight aria-hidden className="size-4" />
        </Link>
      ) : null}
      <p className="mt-3 px-1 text-xs text-fg-muted rail:hidden">No history. Nothing you hear is saved.</p>
    </section>
  );
}
