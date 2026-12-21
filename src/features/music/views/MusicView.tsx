"use client";

import { useState } from "react";
import { Bookmark, BookmarkCheck, ChevronLeft, Music, Search, Trash2, X } from "lucide-react";
import { GuideLink } from "@/core/components/GuideLink";
import { Badge } from "@/core/components/Badge";
import { Button, IconButton } from "@/core/components/Button";
import { EmptyState } from "@/core/components/EmptyState";
import { HighlightedText } from "@/core/components/HighlightedText";
import { Notice } from "@/core/components/Notice";
import { PageHeader } from "@/core/components/PageHeader";
import { Panel } from "@/core/components/Panel";
import { SegmentedControl } from "@/core/components/SegmentedControl";
import { METHOD_LABELS, QUALITY_LABELS } from "@/core/models/match";
import { cn } from "@/core/utils/cn";
import { useBookmarks } from "@/features/bookmarks/viewmodels/useBookmarks";
import { OutputActions } from "@/features/presentation/views/OutputActions";
import { readingClasses } from "@/features/settings/models/reading";
import { useReadingPreferences } from "@/features/settings/viewmodels/useReadingPreferences";
import { ReadingSettings } from "@/features/settings/views/ReadingSettings";
import { AddLyricsPanel, FindLyricsElsewhere } from "./AddLyricsPanel";
import { IdentifyRecordingPanel, OnlineLyricsPanel } from "./OnlinePanels";
import { openSong, useSongLibrary, useSongSearch, type SongLibraryViewModel } from "../viewmodels/useSongLibrary";

export function MusicView() {
  const library = useSongLibrary();
  const reading = library.selectedId !== null;
  return (
    <div className="@container flex flex-col gap-4">
      <PageHeader
        title="Music"
        description="Public-domain hymns and the lyrics you paste, import or look up. Find a song by title or a line you remember."
        actions={<GuideLink href="/guide#music" />}
      />
      <div className="grid grid-cols-[minmax(0,1fr)] gap-4 @4xl:grid-cols-[22rem_minmax(0,1fr)]">
        <div className={cn("flex min-w-0 flex-col gap-4", reading && "hidden @4xl:flex")}>
          <LibraryPanel library={library} />
          <SearchPanel />
          <AddLyricsPanel library={library} />
          <OnlineLyricsPanel onImported={library.adopt} />
          <IdentifyRecordingPanel onOpenSong={openSong} />
        </div>
        <div className={cn("min-w-0", !reading && "hidden @4xl:block")}>
          <SongPanel library={library} />
        </div>
      </div>
    </div>
  );
}

function LibraryPanel({ library }: { library: SongLibraryViewModel }) {
  const bookmarks = useBookmarks("song");
  const { songs } = library;
  return (
    <Panel title="Song library" description={library.desktop ? undefined : "Showing bundled hymns. Imported songs need the desktop app."}>
      <label className="sr-only" htmlFor="song-filter">
        Filter by title or author
      </label>
      <input
        id="song-filter"
        type="search"
        value={library.filter}
        onChange={(e) => library.setFilter(e.target.value)}
        placeholder="Filter by title or author"
        className="mb-3 min-h-10 w-full rounded-control border border-line-strong bg-surface px-3 text-sm text-fg"
      />
      {songs.state === "loading" ? <p className="text-sm text-fg-muted" role="status">Loading…</p> : null}
      {songs.state === "error" ? <Notice tone="warning">{songs.message}</Notice> : null}
      {songs.state === "ready" && library.visible.length === 0 ? (
        <p className="text-sm text-fg-muted">No songs match that filter.</p>
      ) : null}
      <ul className="flex max-h-[26rem] flex-col gap-0.5 overflow-y-auto">
        {library.visible.map((song) => (
          <li key={song.id}>
            <button
              type="button"
              aria-current={library.selectedId === song.id ? "true" : undefined}
              onClick={() => library.select(song.id)}
              className={cn(
                "flex w-full flex-col rounded-control px-3 py-2 text-left hover:bg-sunken",
                library.selectedId === song.id && "bg-accent-soft hover:bg-accent-soft",
              )}
            >
              <span className="flex items-center gap-2 font-bold text-fg">
                {song.title}
                {bookmarks.has({ kind: "song", songId: song.id }) ? (
                  <BookmarkCheck aria-label="Bookmarked" className="size-3.5 text-accent-fg" />
                ) : null}
              </span>
              <span className="text-xs text-fg-muted">
                {song.authors.join(", ") || "Unknown author"} · {song.source === "imported" ? "Imported" : "Bundled"}
              </span>
            </button>
          </li>
        ))}
      </ul>
      {library.notice ? <p className="mt-3 text-xs text-fg-muted">{library.notice}</p> : null}
    </Panel>
  );
}

function SearchPanel() {
  const search = useSongSearch();
  const { result } = search;
  return (
    <Panel title="Find a song" description="A title, or a line of the lyrics.">
      <form
        role="search"
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          void search.submit();
        }}
      >
        <label className="sr-only" htmlFor="song-search">
          Search songs
        </label>
        <input
          id="song-search"
          type="search"
          maxLength={500}
          value={search.query}
          onChange={(e) => search.setQuery(e.target.value)}
          placeholder="“through many dangers toils and snares”"
          className="min-h-10 min-w-0 flex-1 rounded-control border border-line-strong bg-surface px-3 text-sm text-fg"
        />
        <IconButton icon={Search} label="Search" type="submit" variant="primary" disabled={!search.query.trim()} />
      </form>
      <div className="mt-3 flex flex-col gap-2" aria-live="polite">
        {result.state === "unavailable" ? (
          <Notice title="Search needs the desktop app">Lyric search runs in Voxlumeo&apos;s native matcher. Use the filter above to find a title here.</Notice>
        ) : null}
        {result.state === "loading" ? <p className="text-sm text-fg-muted">Searching…</p> : null}
        {result.state === "error" ? <Notice tone="warning">{result.message}</Notice> : null}
        {result.state === "done" ? (
          result.hits.length === 0 ? (
            <>
              <EmptyState icon={Music} title="No matching song">
                Nothing in your library matches closely enough. Try another line, or find the words and paste them in.
              </EmptyState>
              <FindLyricsElsewhere title={search.query} />
            </>
          ) : (
            <>
              {result.hits.map((hit) => (
                <div key={hit.songId} className="rounded-control border border-line p-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <p className="font-bold text-fg">{hit.title}</p>
                    <Badge tone={hit.quality === "strong" ? "discovery" : "neutral"}>
                      {hit.matchedOn === "title" ? "Title" : METHOD_LABELS[hit.method]} · {QUALITY_LABELS[hit.quality]}
                    </Badge>
                  </div>
                  {hit.sectionLabel ? <p className="text-xs font-bold text-fg-muted">{hit.sectionLabel}</p> : null}
                  <p className="mt-1 line-clamp-3 text-sm text-fg-muted">
                    <HighlightedText text={hit.excerpt} ranges={hit.highlights} />
                  </p>
                  <Button size="sm" variant="ghost" className="mt-1 -ml-2" onClick={() => openSong(hit.songId)}>
                    Open song
                  </Button>
                </div>
              ))}
              <Button size="sm" variant="ghost" icon={X} className="self-start" onClick={search.clear}>
                Clear results
              </Button>
            </>
          )
        ) : null}
      </div>
    </Panel>
  );
}

const BLOCK_SIZES = [
  { value: "1", label: "1" },
  { value: "2", label: "2" },
  { value: "3", label: "3" },
  { value: "4", label: "4" },
] as const;

function SongPanel({ library }: { library: SongLibraryViewModel }) {
  const [prefs] = useReadingPreferences();
  const bookmarks = useBookmarks("song");
  const [confirmRemove, setConfirmRemove] = useState(false);
  const [removeError, setRemoveError] = useState<string | null>(null);
  const { song } = library;

  if (!song) {
    return (
      <Panel title="Song" hideTitle className="h-full">
        <EmptyState icon={Music} title="Choose a song">
          Pick a song from the library or search for a line to read its lyrics and prepare it for presentation.
        </EmptyState>
      </Panel>
    );
  }
  if (song.state !== "ready") {
    return (
      <Panel title="Song" hideTitle>
        {song.state === "loading" ? <p className="text-sm text-fg-muted" role="status">Loading…</p> : <Notice tone="warning">{song.message}</Notice>}
      </Panel>
    );
  }

  const s = song.value;
  const target = { kind: "song" as const, songId: s.id };
  const marked = bookmarks.has(target);

  return (
    <Panel
      title={s.title}
      description={s.authors.join(" · ")}
      actions={
        <>
          <Button size="sm" variant="ghost" icon={ChevronLeft} className="@4xl:hidden" onClick={library.close}>
            Library
          </Button>
          <IconButton
            icon={marked ? BookmarkCheck : Bookmark}
            label={marked ? "Remove bookmark" : "Bookmark"}
            aria-pressed={marked}
            size="sm"
            variant="ghost"
            onClick={() => bookmarks.toggle(target, s.title)}
          />
        </>
      }
      bodyClassName="gap-4"
    >
      <div className="flex flex-col gap-3 rounded-control border border-line p-3">
        <SegmentedControl
          label="Lines per screen"
          options={BLOCK_SIZES}
          value={String(library.linesPerBlock) as "1" | "2" | "3" | "4"}
          onChange={(v) => library.setLinesPerBlock(Number(v))}
        />
        <OutputActions contentRef={library.contentRef} title={s.title} subtitle={s.authors[0] ?? ""} />
        <p className="text-xs text-fg-muted">
          Live songs advance only when you choose Next. Timed sync is not used for live singing.
        </p>
      </div>
      <ReadingSettings />
      <div className={cn("mx-auto flex w-full flex-col gap-5", readingClasses(prefs))}>
        {library.sections.map((section, i) => (
          <section key={`${section.id}-${i}`} aria-label={section.label}>
            <h3 className="mb-1 text-xs font-bold tracking-wide text-accent-fg uppercase">{section.label}</h3>
            <p className={cn("text-fg", section.kind === "chorus" && "italic")}>
              {section.lines.map((line, j) => (
                <span key={j} className="block">
                  {line}
                </span>
              ))}
            </p>
          </section>
        ))}
      </div>
      {s.credit ? <p className="text-xs font-bold text-fg">{s.credit}</p> : null}
      <p className="text-xs text-fg-muted">{s.rights}</p>
      {s.source === "imported" ? (
        <div className="flex flex-wrap items-center gap-2 border-t border-line pt-3">
          {confirmRemove ? (
            <>
              <span className="text-sm text-fg">Remove “{s.title}” from this device?</span>
              <Button
                size="sm"
                icon={Trash2}
                onClick={async () => {
                  setRemoveError(await library.remove(s.id));
                  setConfirmRemove(false);
                }}
              >
                Remove
              </Button>
              <Button size="sm" variant="ghost" onClick={() => setConfirmRemove(false)}>
                Cancel
              </Button>
            </>
          ) : (
            <Button size="sm" variant="ghost" icon={Trash2} onClick={() => setConfirmRemove(true)}>
              Remove imported song
            </Button>
          )}
          {removeError ? <Notice tone="warning">{removeError}</Notice> : null}
        </div>
      ) : null}
    </Panel>
  );
}
