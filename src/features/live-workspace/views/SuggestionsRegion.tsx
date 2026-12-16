"use client";

import { Inbox } from "lucide-react";
import { EmptyState } from "@/core/components/EmptyState";
import { Panel } from "@/core/components/Panel";
import { SegmentedControl } from "@/core/components/SegmentedControl";
import { CONTENT_TYPE_META, describeFocus } from "@/features/recognition/models/contentType";
import { useRecognitionFocus } from "@/features/recognition/viewmodels/useRecognitionFocus";
import type { SuggestionFilter } from "../viewmodels/useLiveWorkspace";

const FILTER_OPTIONS = [
  { value: "all", label: "All" },
  { value: "music", label: CONTENT_TYPE_META.music.label, icon: CONTENT_TYPE_META.music.icon },
  { value: "scripture", label: CONTENT_TYPE_META.scripture.label, icon: CONTENT_TYPE_META.scripture.icon },
  { value: "books", label: CONTENT_TYPE_META.books.label, icon: CONTENT_TYPE_META.books.icon },
] as const;

export interface SuggestionsRegionProps {
  filter: SuggestionFilter;
  onFilterChange: (filter: SuggestionFilter) => void;
}

/**
 * Ranked suggestion queue. Suggestions never steal focus, never navigate and
 * never change program output (populated from Phase 3/5).
 */
export function SuggestionsRegion({ filter, onFilterChange }: SuggestionsRegionProps) {
  const { focus } = useRecognitionFocus();

  return (
    <Panel title="Suggestions" className="flex-1" bodyClassName="gap-4" description={`Focus: ${describeFocus(focus)}`}>
      <SegmentedControl
        label="Filter suggestions"
        hideLabel
        options={FILTER_OPTIONS}
        value={filter}
        onChange={onFilterChange}
      />
      <div aria-live="polite" aria-atomic="false" className="flex flex-1 flex-col">
        <EmptyState icon={Inbox} title="No suggestions yet">
          While you listen, possible matches appear here with their evidence and source. Nothing reaches your audience
          until you preview it and choose <strong className="text-fg">Go live</strong>.
        </EmptyState>
      </div>
    </Panel>
  );
}
