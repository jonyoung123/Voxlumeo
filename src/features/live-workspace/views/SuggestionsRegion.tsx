"use client";

import { Inbox, Pause, Play } from "lucide-react";
import Link from "next/link";
import { Badge } from "@/core/components/Badge";
import { Notice } from "@/core/components/Notice";
import { Button } from "@/core/components/Button";
import { EmptyState } from "@/core/components/EmptyState";
import { Panel } from "@/core/components/Panel";
import { SegmentedControl } from "@/core/components/SegmentedControl";
import { useAudio, useElapsedSeconds } from "@/features/audio-listener/viewmodels/audioStore";
import { hasSession } from "@/features/audio-listener/models/audioSession";
import { useOutputs } from "@/features/presentation/viewmodels/presentationStore";
import { CONTENT_TYPE_META, describeFocus } from "@/features/recognition/models/contentType";
import { candidateType, describeEngine, filterCandidates } from "@/features/recognition/models/recognition";
import { suggestionActions, useRecognition } from "@/features/recognition/viewmodels/recognitionStore";
import { useRecognitionFocus } from "@/features/recognition/viewmodels/useRecognitionFocus";
import { requestLyricsLookup } from "@/features/music/viewmodels/lyricsLookup";
import { SuggestionCard } from "@/features/recognition/views/SuggestionCard";
import type { SuggestionFilter } from "../viewmodels/useLiveWorkspace";

export interface SuggestionsRegionProps {
  filter: SuggestionFilter;
  onFilterChange: (filter: SuggestionFilter) => void;
}

/**
 * Ranked suggestion queue. Suggestions never steal focus, never navigate and
 * never change program output: each card waits for an operator action.
 */
export function SuggestionsRegion({ filter, onFilterChange }: SuggestionsRegionProps) {
  const { focus } = useRecognitionFocus();
  const { status, suggestions, runtime } = useRecognition();
  const { snapshot } = useAudio();
  const seconds = useElapsedSeconds();
  const outputs = useOutputs();
  const all = suggestions.candidates;
  const count = (type: "music" | "scripture" | "books") => all.filter((c) => candidateType(c) === type).length;
  const options = [
    { value: "all", label: all.length ? `All ${all.length}` : "All" },
    ...(["music", "scripture", "books"] as const).map((type) => ({
      value: type,
      label: count(type) ? `${CONTENT_TYPE_META[type].label} ${count(type)}` : CONTENT_TYPE_META[type].label,
      icon: CONTENT_TYPE_META[type].icon,
    })),
  ] as const;
  const shown = filterCandidates(all, filter);
  const paused = status?.suggestionsPaused ?? false;
  const engine = describeEngine(status);
  const listening = hasSession(snapshot.state);
  const degraded = (status?.dropped ?? 0) > 0;
  const auto = status?.autoIdentify;

  return (
    <Panel
      title="Suggestions"
      className="flex-1"
      bodyClassName="gap-4"
      description={`Focus: ${describeFocus(focus)}`}
      actions={
        runtime === "desktop" ? (
          <Button
            size="sm"
            icon={paused ? Play : Pause}
            aria-pressed={paused}
            onClick={() => void suggestionActions.setPaused(!paused)}
          >
            {paused ? "Resume suggestions" : "Pause suggestions"}
          </Button>
        ) : null
      }
    >
      <SegmentedControl label="Filter suggestions" hideLabel options={options} value={filter} onChange={onFilterChange} />
      {runtime === "desktop" && listening ? (
        <div className="flex flex-wrap gap-1.5 text-xs">
          <Badge tone={engine.tone}>{engine.label}</Badge>
          {paused ? <Badge tone="warning">Suggestions paused</Badge> : null}
          {degraded ? (
            <Badge tone="warning">Falling behind: {status?.dropped} speech windows skipped</Badge>
          ) : null}
          {auto?.enabled ? (
            <Badge tone={auto.state === "identifying" ? "accent" : "neutral"}>
              {auto.state === "identifying" ? "Identifying recording…" : "Auto-identify on"}
            </Badge>
          ) : null}
        </div>
      ) : null}
      {runtime === "desktop" && listening && auto?.message ? <Notice tone="warning">{auto.message}</Notice> : null}
      {runtime === "desktop" && listening && auto?.heard ? (
        <p className="rounded-control bg-sunken px-3 py-2 text-sm text-fg">
          <span className="text-fg-muted">Recording identified (online): </span>
          <strong>{auto.heard.title}</strong> · {auto.heard.artist}{" "}
          <button
            type="button"
            className="ml-1 rounded-control px-1 font-bold text-warning-fg underline underline-offset-2 focus-visible:outline-2"
            onClick={() => void suggestionActions.rejectIdentifiedSong()}
          >
            Wrong song
          </button>
          {auto.heard.librarySongId ? (
            <span className="text-fg-muted"> — in your library, see its card.</span>
          ) : (
            <>
              {" "}
              <Link
                className="font-bold text-accent-fg underline"
                href="/music"
                onClick={() => auto.heard && requestLyricsLookup(auto.heard.title, auto.heard.artist)}
              >
                Get its lyrics
              </Link>
            </>
          )}
        </p>
      ) : null}
      <div aria-live="polite" aria-atomic="false" aria-relevant="additions" className="flex flex-1 flex-col gap-3">
        {shown.length > 0 ? (
          shown.map((candidate) => (
            <SuggestionCard
              key={candidate.id}
              candidate={candidate}
              nowMs={seconds * 1000}
              outputReady={outputs.runtime === "desktop"}
            />
          ))
        ) : status?.engine === "noModel" && listening ? (
          <EmptyState icon={Inbox} title="No speech model installed">
            Listening works, but nothing can be recognised until you download a speech model.{" "}
            <Link className="font-bold text-accent-fg underline" href="/settings#recognition">
              Open Recognition settings
            </Link>
          </EmptyState>
        ) : (
          <EmptyState icon={Inbox} title={all.length > 0 ? "Nothing in this filter" : "No suggestions yet"}>
            {listening
              ? "Listening. When speech matches a Bible passage, a hymn in your library or an indexed book, it appears here with the words that matched. Ordinary speech produces nothing."
              : "While you listen, possible matches appear here with their evidence and source."}{" "}
            Nothing reaches your audience until you choose <strong className="text-fg">Go live</strong>.
          </EmptyState>
        )}
      </div>
    </Panel>
  );
}
