"use client";

import { useEffect, useRef } from "react";
import {
  Bookmark,
  BookmarkCheck,
  ChevronLeft,
  ChevronRight,
  Copy,
  Minus,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { GuideLink } from "@/core/components/GuideLink";
import { Badge } from "@/core/components/Badge";
import { Button, IconButton } from "@/core/components/Button";
import { EmptyState } from "@/core/components/EmptyState";
import { Select } from "@/core/components/FormControls";
import { HighlightedText } from "@/core/components/HighlightedText";
import { Notice } from "@/core/components/Notice";
import { PageHeader } from "@/core/components/PageHeader";
import { Panel } from "@/core/components/Panel";
import { cn } from "@/core/utils/cn";
import { useBookmarks } from "@/features/bookmarks/viewmodels/useBookmarks";
import { OutputActions } from "@/features/presentation/views/OutputActions";
import { notify } from "@/features/presentation/viewmodels/presentationStore";
import { readingClasses } from "@/features/settings/models/reading";
import { useReadingPreferences } from "@/features/settings/viewmodels/useReadingPreferences";
import { ReadingSettings } from "@/features/settings/views/ReadingSettings";
import { METHOD_LABELS, QUALITY_LABELS, type ScriptureHit } from "../models/bible";
import { localEditionFor } from "../models/onlineBible";
import { openInReader, useBibleReader, type BibleReaderViewModel } from "../viewmodels/useBibleReader";
import { useOnlineBible } from "../viewmodels/useOnlineBible";
import { useScriptureSearch } from "../viewmodels/useScriptureSearch";
import { copyText } from "@/core/utils/clipboard";

export function BibleView() {
  const reader = useBibleReader();
  return (
    <div className="@container flex flex-col gap-4">
      <PageHeader
        title="Bible"
        description="Read and search Scripture offline. No microphone or model needed."
        actions={<GuideLink href="/guide#bible" />}
      />
      <div className="grid grid-cols-[minmax(0,1fr)] gap-4 @4xl:grid-cols-[minmax(0,1fr)_22rem]">
        <ReaderPanel reader={reader} />
        <div className="flex min-w-0 flex-col gap-4">
          <SearchPanel edition={reader.edition ? localEditionFor(reader.edition.id) : null} online={Boolean(reader.edition?.online)} />
          <BookmarksPanel reader={reader} />
        </div>
      </div>
    </div>
  );
}

function ReaderPanel({ reader }: { reader: BibleReaderViewModel }) {
  const [prefs] = useReadingPreferences();
  const bookmarks = useBookmarks("scripture");
  const listRef = useRef<HTMLOListElement>(null);
  const { focusVerse, consumeFocus, status } = reader;

  // Scroll to a verse opened from search or a bookmark, once it has rendered.
  useEffect(() => {
    if (status !== "ready" || focusVerse === null) return;
    const el = listRef.current?.querySelector<HTMLElement>(`[data-verse="${focusVerse}"]`);
    el?.scrollIntoView({ block: "center" });
    consumeFocus();
  }, [status, focusVerse, consumeFocus]);

  const { book, chapter, edition, selection } = reader;
  const chapterOptions = book
    ? Array.from({ length: book.chapters }, (_, i) => ({ value: String(i + 1), label: `Chapter ${i + 1}` }))
    : [];
  const verseTarget = book
    ? { kind: "scripture" as const, book: book.code, chapter, verse: selection?.start ?? null }
    : null;
  const marked = verseTarget ? bookmarks.has(verseTarget) : false;

  async function copySelection() {
    if (await copyText(reader.selectedText())) notify(`Copied ${reader.label}.`);
    else notify("Copy didn't work here. Select the text and press ⌘C.", "warning");
  }

  return (
    <Panel title="Bible reader" hideTitle bodyClassName="gap-4">
      <div className="flex flex-wrap items-end gap-2">
        <label className="flex min-w-36 flex-1 flex-col gap-1 text-xs font-bold text-fg-muted">
          Edition
          <Select
            className="@lg:w-full"
            value={edition?.id ?? ""}
            onChange={(e) => reader.setEdition(e.target.value)}
            options={reader.editions.map((e) => ({ value: e.id, label: `${e.abbreviation} · ${e.name}${e.online ? " (online)" : ""}` }))}
          />
        </label>
        <label className="flex min-w-36 flex-1 flex-col gap-1 text-xs font-bold text-fg-muted">
          Book
          <Select
            className="@lg:w-full"
            value={book?.code ?? ""}
            onChange={(e) => reader.goTo(e.target.value, 1)}
            options={reader.books.map((b) => ({ value: b.code, label: b.name }))}
          />
        </label>
        <label className="flex min-w-28 flex-col gap-1 text-xs font-bold text-fg-muted">
          Chapter
          <Select
            className="@lg:w-36"
            value={String(chapter)}
            onChange={(e) => book && reader.goTo(book.code, Number(e.target.value))}
            options={chapterOptions}
          />
        </label>
        <div className="flex gap-1">
          <IconButton icon={ChevronLeft} label="Previous chapter" disabled={!reader.canStep.previous} onClick={() => reader.step(-1)} />
          <IconButton icon={ChevronRight} label="Next chapter" disabled={!reader.canStep.next} onClick={() => reader.step(1)} />
        </div>
      </div>

      <ReadingSettings />

      {reader.status === "error" ? (
        <Notice tone="warning" title="Bible text unavailable">
          {reader.error}
        </Notice>
      ) : reader.status === "loading" ? (
        <p className="py-10 text-center text-sm text-fg-muted" role="status">
          Loading…
        </p>
      ) : (
        <article aria-label={`${reader.book?.name ?? ""} chapter ${chapter}`} className="mx-auto w-full">
          <h2 className="mb-3 text-xl font-extrabold text-fg">
            {reader.book?.name} {chapter}
            <span className="ml-2 align-middle text-sm font-bold text-fg-muted">{edition?.abbreviation}</span>
          </h2>
          <p className="sr-only">Select a verse to present or bookmark it. Shift-select to choose a range.</p>
          <ol ref={listRef} className={cn("mx-auto flex flex-col", readingClasses(prefs))}>
            {reader.verses.map((verse) => {
              const selected = selection !== null && verse.number >= selection.start && verse.number <= selection.end;
              return (
                <li key={verse.number} data-verse={verse.number}>
                  <button
                    type="button"
                    aria-pressed={selected}
                    onClick={(e) => reader.select(verse.number, e.shiftKey)}
                    className={cn(
                      "w-full rounded-control px-2 py-1 text-left text-fg transition-colors hover:bg-sunken",
                      selected && "bg-accent-soft hover:bg-accent-soft",
                    )}
                  >
                    <sup className="mr-1.5 font-mono text-[0.7em] font-bold text-accent-fg">{verse.number}</sup>
                    {verse.text}
                  </button>
                </li>
              );
            })}
          </ol>
          {edition?.online ? (
            <OnlineCredit notice={reader.notice} />
          ) : edition ? (
            <p className="mt-6 text-xs text-fg-muted">{edition.rightsNotice}</p>
          ) : null}
        </article>
      )}

      {selection && book ? (
        <div
          role="region"
          aria-label="Selected passage"
          className="sticky bottom-2 z-10 flex flex-col gap-2 rounded-card border border-line-strong bg-surface p-3 shadow-card"
        >
          <div className="flex flex-wrap items-center gap-2">
            <p className="mr-auto font-bold text-fg">{reader.label}</p>
            <IconButton icon={Minus} label="One verse fewer" size="sm" variant="ghost" disabled={selection.end <= selection.start} onClick={() => reader.adjustEnd(-1)} />
            <IconButton icon={Plus} label="One verse more" size="sm" variant="ghost" onClick={() => reader.adjustEnd(1)} />
            <IconButton icon={Copy} label="Copy passage" size="sm" variant="ghost" onClick={() => void copySelection()} />
            <IconButton
              icon={marked ? BookmarkCheck : Bookmark}
              label={marked ? "Remove bookmark" : "Bookmark"}
              size="sm"
              variant="ghost"
              aria-pressed={marked}
              onClick={() => verseTarget && bookmarks.toggle(verseTarget, `${book.name} ${chapter}${selection ? `:${selection.start}` : ""}`)}
            />
            <IconButton icon={X} label="Clear selection" size="sm" variant="ghost" onClick={reader.clearSelection} />
          </div>
          <OutputActions contentRef={reader.selectionRef} title={reader.label} subtitle={edition?.abbreviation ?? ""} />
        </div>
      ) : null}
    </Panel>
  );
}

/** API.Bible's free plan asks for the copyright and a visible link to api.bible. */
function OnlineCredit({ notice }: { notice: string | null }) {
  const online = useOnlineBible();
  return (
    <div className="mt-6 flex flex-col gap-1 text-xs text-fg-muted">
      <p>{notice}</p>
      <p>
        Online version, shown with your API.Bible key. Check the publisher&apos;s terms before projecting or broadcasting it.{" "}
        <button type="button" className="font-bold text-accent-fg underline" onClick={() => online.openPage("home")}>
          api.bible
        </button>
      </p>
    </div>
  );
}

function SearchPanel({ edition, online }: { edition: string | null; online: boolean }) {
  const search = useScriptureSearch(edition);
  const { result } = search;

  return (
    <Panel
      title="Search"
      description={
        online
          ? "A reference such as “John 3 16”, or words you remember. Words are matched in the WEB; results open in your online version."
          : "A reference such as “John 3 16”, or words you remember."
      }
    >
      <form
        role="search"
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          void search.submit();
        }}
      >
        <label className="sr-only" htmlFor="scripture-search">
          Search Scripture
        </label>
        <input
          id="scripture-search"
          type="search"
          value={search.query}
          maxLength={500}
          onChange={(e) => search.setQuery(e.target.value)}
          placeholder="John 3 16 or “the lord is my shepherd”"
          className="min-h-10 min-w-0 flex-1 rounded-control border border-line-strong bg-surface px-3 text-sm text-fg"
        />
        <IconButton icon={Search} label="Search" type="submit" variant="primary" disabled={!search.query.trim()} />
      </form>

      <div className="mt-3 flex flex-col gap-2" aria-live="polite">
        {search.status === "unavailable" ? (
          <Notice title="Search needs the desktop app">
            Reference and phrase search run in Voxlumeo&apos;s native matcher. In the browser preview, use the book and
            chapter selectors to read.
          </Notice>
        ) : null}
        {search.status === "loading" ? <p className="text-sm text-fg-muted">Searching…</p> : null}
        {search.status === "error" ? <Notice tone="warning">{search.error}</Notice> : null}
        {search.status === "done" && result ? (
          <>
            {result.reference ? (
              <ResultCard
                title={result.reference.label}
                badge={<Badge tone="accent">Reference</Badge>}
                text={result.reference.text ?? "This reference is not in the selected edition."}
                onOpen={() =>
                  openInReader(
                    result.reference!.book,
                    result.reference!.chapter,
                    result.reference!.verseStart
                      ? { start: result.reference!.verseStart, end: result.reference!.verseEnd ?? result.reference!.verseStart }
                      : null,
                  )
                }
              />
            ) : null}
            {result.results.map((hit) => (
              <HitCard key={`${hit.book}.${hit.chapter}.${hit.verseStart}`} hit={hit} />
            ))}
            {result.noMatch && !result.reference ? (
              <EmptyState icon={Search} title="No matching passage">
                Nothing in this edition matches closely enough. Try fewer words, a different edition, or a reference.
              </EmptyState>
            ) : null}
            {result.results.length > 0 || result.reference ? (
              <Button size="sm" variant="ghost" icon={X} onClick={search.clear} className="self-start">
                Clear results
              </Button>
            ) : null}
          </>
        ) : null}
      </div>
    </Panel>
  );
}

function HitCard({ hit }: { hit: ScriptureHit }) {
  return (
    <ResultCard
      title={hit.label}
      badge={
        <Badge tone={hit.quality === "strong" ? "discovery" : "neutral"}>
          {METHOD_LABELS[hit.method]} · {QUALITY_LABELS[hit.quality]}
        </Badge>
      }
      text={<HighlightedText text={hit.text} ranges={hit.highlights} />}
      onOpen={() => openInReader(hit.book, hit.chapter, { start: hit.verseStart, end: hit.verseEnd })}
    />
  );
}

function ResultCard({ title, badge, text, onOpen }: { title: string; badge: React.ReactNode; text: React.ReactNode; onOpen: () => void }) {
  return (
    <div className="rounded-control border border-line p-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="font-bold text-fg">{title}</p>
        {badge}
      </div>
      <p className="mt-1 line-clamp-4 text-sm text-fg-muted">{text}</p>
      <Button size="sm" variant="ghost" className="mt-1 -ml-2" onClick={onOpen}>
        Open in reader
      </Button>
    </div>
  );
}

function BookmarksPanel({ reader }: { reader: BibleReaderViewModel }) {
  const bookmarks = useBookmarks("scripture");
  return (
    <Panel title="Bookmarks" description="References you saved. Voxlumeo keeps no reading history.">
      {bookmarks.items.length === 0 ? (
        <p className="text-sm text-fg-muted">Select a verse and choose Bookmark to save it here.</p>
      ) : (
        <ul className="flex flex-col gap-1">
          {bookmarks.items.map((b) =>
            b.target.kind === "scripture" ? (
              <li key={b.id} className="flex items-center gap-1">
                <button
                  type="button"
                  className="min-h-9 flex-1 rounded-control px-2 text-left text-sm font-bold text-fg hover:bg-sunken"
                  onClick={() => {
                    const t = b.target as Extract<typeof b.target, { kind: "scripture" }>;
                    const known = reader.books.some((bk) => bk.code === t.book);
                    if (known) openInReader(t.book, t.chapter, t.verse ? { start: t.verse, end: t.verse } : null);
                  }}
                >
                  {b.label}
                </button>
                <IconButton icon={Trash2} label={`Remove bookmark ${b.label}`} size="sm" variant="ghost" onClick={() => bookmarks.remove(b.id)} />
              </li>
            ) : null,
          )}
        </ul>
      )}
    </Panel>
  );
}
