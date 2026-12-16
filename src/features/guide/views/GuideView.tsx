"use client";

import Link from "next/link";
import { ArrowRight, Lightbulb } from "lucide-react";
import type { Ref } from "react";
import { Badge, type BadgeTone } from "@/core/components/Badge";
import { Button } from "@/core/components/Button";
import { MasterDetail, type MasterDetailItem } from "@/core/components/MasterDetail";
import { Notice } from "@/core/components/Notice";
import { PageHeader } from "@/core/components/PageHeader";
import { cn } from "@/core/utils/cn";
import {
  DEFAULT_GUIDE,
  GUIDES,
  availabilityLabel,
  getGuide,
  guideAvailability,
  nextGuide,
  type Guide,
  type GuideAvailability,
  type GuideId,
} from "../models/guides";
import { useGuideTopic } from "../viewmodels/useGuideTopic";

const AVAILABILITY_TONE: Record<GuideAvailability["status"], BadgeTone> = {
  available: "discovery",
  partial: "accent",
  planned: "warning",
};

function shortBadge(availability: GuideAvailability): MasterDetailItem<GuideId>["badge"] {
  if (availability.status === "planned") return { label: `Phase ${availability.phase}`, tone: "warning" };
  if (availability.status === "partial") return { label: "Partly", tone: "accent" };
  return undefined;
}

function GuidePanel({
  guide,
  headingRef,
  onNext,
}: {
  guide: Guide;
  headingRef: Ref<HTMLHeadingElement>;
  onNext: (id: GuideId) => void;
}) {
  const Icon = guide.icon;
  const availability = guideAvailability(guide);
  const next = nextGuide(guide.id);
  const headingId = `guide-${guide.id}-heading`;

  return (
    <article aria-labelledby={headingId} className="flex min-w-0 flex-col gap-5">
      <header className="flex items-start gap-3">
        <span className="flex size-11 shrink-0 items-center justify-center rounded-button bg-accent-soft text-accent-fg">
          <Icon aria-hidden className="size-5" />
        </span>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <h2 id={headingId} ref={headingRef} tabIndex={-1} className="text-xl font-extrabold text-fg outline-none">
              {guide.title}
            </h2>
            <Badge tone={AVAILABILITY_TONE[availability.status]}>{availabilityLabel(availability)}</Badge>
          </div>
          <p className="mt-0.5 text-sm text-fg-muted">{guide.summary}</p>
        </div>
      </header>

      {availability.status !== "available" ? (
        <Notice title={availability.status === "planned" ? "A look ahead" : "Some steps aren't in this build yet"}>
          {"This guide describes how the feature will work. Steps marked “Coming in Phase …” aren't available in this build yet."}
        </Notice>
      ) : null}

      <ol className="flex flex-col" aria-label={`${guide.title}: ${guide.steps.length} steps`}>
        {guide.steps.map((step, index) => {
          const last = index === guide.steps.length - 1;
          const planned = step.availableInPhase !== undefined;
          return (
            <li key={step.title} className="relative flex gap-3 sm:gap-4">
              {/* Number + connecting line */}
              <div aria-hidden className="flex flex-col items-center">
                <span
                  className={cn(
                    "flex size-8 shrink-0 items-center justify-center rounded-full text-sm font-extrabold",
                    planned ? "border-2 border-dashed border-line-strong bg-surface text-fg-muted" : "bg-accent text-on-accent",
                  )}
                >
                  {index + 1}
                </span>
                {!last ? <span className="w-0.5 flex-1 bg-line" /> : null}
              </div>

              <div
                className={cn(
                  "mb-4 min-w-0 flex-1 rounded-card border border-line bg-surface p-4 shadow-card",
                  last && "mb-0",
                )}
              >
                <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
                  <h3 className="font-bold text-fg">
                    <span className="sr-only">{`Step ${index + 1}: `}</span>
                    {step.title}
                  </h3>
                  {planned ? <Badge tone="warning">{`Coming in Phase ${step.availableInPhase}`}</Badge> : null}
                </div>
                <p className="mt-1 text-sm text-fg-muted">{step.body}</p>
                {step.tip ? (
                  <p className="mt-3 flex gap-2 rounded-control bg-sunken px-3 py-2 text-sm text-fg">
                    <Lightbulb aria-hidden className="mt-0.5 size-4 shrink-0 text-accent-fg" />
                    <span>
                      <span className="sr-only">Tip: </span>
                      {step.tip}
                    </span>
                  </p>
                ) : null}
                {step.link ? (
                  <Link
                    href={step.link.href}
                    className="mt-3 inline-flex items-center gap-1.5 rounded-control text-sm font-bold text-accent-fg underline-offset-4 hover:underline"
                  >
                    {step.link.label}
                    <ArrowRight aria-hidden className="size-4" />
                  </Link>
                ) : null}
              </div>
            </li>
          );
        })}
      </ol>

      {next ? (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-card border border-line bg-canvas p-4">
          <div className="min-w-0">
            <p className="text-xs font-bold uppercase tracking-wide text-fg-muted">Next guide</p>
            <p className="font-bold text-fg">{next.title}</p>
          </div>
          <Button variant="secondary" trailing={<ArrowRight aria-hidden className="size-4" />} onClick={() => onNext(next.id)}>
            Continue
          </Button>
        </div>
      ) : null}
    </article>
  );
}

/** Built-in, step-by-step help for every feature. Static content; nothing is tracked. */
export function GuideView() {
  const { selected, select } = useGuideTopic();

  const items: MasterDetailItem<GuideId>[] = GUIDES.map((guide) => ({
    id: guide.id,
    label: guide.title,
    icon: guide.icon,
    summary: `${guide.steps.length} steps · ${guide.summary}`,
    badge: shortBadge(guideAvailability(guide)),
  }));

  return (
    <div className="flex flex-col gap-5">
      <PageHeader title="Guide" description="Step-by-step help for every part of Voxlumeo." />
      <MasterDetail
        listLabel="Guides"
        backLabel="All guides"
        items={items}
        selected={selected}
        fallback={DEFAULT_GUIDE}
        onSelect={select}
      >
        {(active, headingRef) => (
          <GuidePanel
            key={active}
            guide={getGuide(active)}
            headingRef={headingRef}
            onNext={(id) => {
              select(id);
              // Start the next guide from its title, wherever the panel is.
              requestAnimationFrame(() => {
                const heading = document.getElementById(`guide-${id}-heading`);
                heading?.focus();
                heading?.scrollIntoView({ block: "start" });
              });
            }}
          />
        )}
      </MasterDetail>
    </div>
  );
}
