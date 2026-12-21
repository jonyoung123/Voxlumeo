"use client";

import { useId, useState } from "react";
import { BellOff, Eye, ListPlus, Radio, X } from "lucide-react";
import { Badge } from "@/core/components/Badge";
import { Button, IconButton } from "@/core/components/Button";
import { HighlightedText } from "@/core/components/HighlightedText";
import { QUALITY_LABELS } from "@/core/models/match";
import { CONTENT_TYPE_META } from "../models/contentType";
import {
  CANDIDATE_METHOD_LABELS,
  STATUS_LABELS,
  candidateType,
  describeAge,
  qualityTone,
  type Alternative,
  type Candidate,
} from "../models/recognition";
import { suggestionActions } from "../viewmodels/recognitionStore";

/**
 * One suggestion. Every action is a button the operator presses; nothing
 * here takes focus, navigates or changes the audience output by itself.
 */
export function SuggestionCard({ candidate, nowMs, outputReady }: { candidate: Candidate; nowMs: number; outputReady: boolean }) {
  const headingId = useId();
  const [alternative, setAlternative] = useState<Alternative | undefined>(undefined);
  const type = candidateType(candidate);
  const Icon = CONTENT_TYPE_META[type].icon;
  const status = STATUS_LABELS[candidate.status];
  const shown = alternative ?? null;

  return (
    <article aria-labelledby={headingId} className="flex flex-col gap-2 rounded-card border border-line bg-surface p-3">
      <header className="flex items-start gap-2">
        <span className="mt-0.5 flex size-7 shrink-0 items-center justify-center rounded-full bg-sunken text-fg-muted">
          <Icon aria-hidden className="size-4" />
        </span>
        <div className="min-w-0 flex-1">
          <h3 id={headingId} className="truncate text-sm font-bold text-fg">
            {shown ? shown.title : candidate.title}
          </h3>
          <p className="truncate text-xs text-fg-muted">
            {CONTENT_TYPE_META[type].label}
            {candidate.subtitle && candidate.subtitle !== "Scripture" ? ` · ${candidate.subtitle}` : ""}
          </p>
        </div>
        <span className="shrink-0 text-xs text-fg-muted">{describeAge(candidate.lastSeenMs, nowMs)}</span>
      </header>

      <div className="flex flex-wrap gap-1.5">
        <Badge tone={qualityTone(shown?.quality ?? candidate.quality)}>{QUALITY_LABELS[shown?.quality ?? candidate.quality]}</Badge>
        {!shown ? <Badge>{CANDIDATE_METHOD_LABELS[candidate.method]}</Badge> : <Badge>Alternative</Badge>}
        {candidate.hits > 1 ? <Badge>Heard {candidate.hits}×</Badge> : null}
        {status ? <Badge tone={candidate.status === "live" ? "live" : "accent"}>{status}</Badge> : null}
      </div>

      <blockquote className="line-clamp-4 text-sm text-fg">
        {shown ? shown.excerpt : <HighlightedText text={candidate.excerpt} ranges={candidate.highlights} />}
      </blockquote>
      <p className="line-clamp-2 text-xs text-fg-muted">
        <span className="font-bold">Heard:</span> “{candidate.heard}”
      </p>

      {candidate.alternatives.length > 0 ? (
        <div className="flex flex-wrap items-center gap-1.5 text-xs">
          <span className="text-fg-muted">Also possible:</span>
          {shown ? (
            <button type="button" className="rounded-button px-1.5 py-0.5 font-bold text-accent-fg underline hover:bg-accent-soft" onClick={() => setAlternative(undefined)}>
              {candidate.title}
            </button>
          ) : null}
          {candidate.alternatives
            .filter((a) => a !== shown)
            .map((a) => (
              <button
                key={a.title}
                type="button"
                className="rounded-button px-1.5 py-0.5 font-bold text-accent-fg underline hover:bg-accent-soft"
                onClick={() => setAlternative(a)}
              >
                {a.title}
              </button>
            ))}
        </div>
      ) : null}

      <div className="flex flex-wrap items-center gap-1.5">
        <Button size="sm" icon={Eye} onClick={() => void suggestionActions.preview(candidate, alternative)}>
          Preview
        </Button>
        <Button size="sm" icon={ListPlus} onClick={() => void suggestionActions.queue(candidate, alternative)}>
          Queue
        </Button>
        <Button
          size="sm"
          variant="live"
          icon={Radio}
          disabled={!outputReady}
          onClick={() => void suggestionActions.goLive(candidate, alternative)}
        >
          Go live
        </Button>
        <span className="ml-auto flex gap-0.5">
          <IconButton size="sm" icon={BellOff} label={`Snooze ${candidate.title}`} onClick={() => void suggestionActions.snooze(candidate)} />
          <IconButton size="sm" icon={X} label={`Dismiss ${candidate.title}`} onClick={() => void suggestionActions.dismiss(candidate)} />
        </span>
      </div>
    </article>
  );
}
