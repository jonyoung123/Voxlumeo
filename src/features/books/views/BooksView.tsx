"use client";

import { useEffect, useRef, useState } from "react";
import {
  Bookmark,
  BookmarkCheck,
  BookOpen,
  ChevronLeft,
  ChevronRight,
  Copy,
  Library,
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
import { ImportForm } from "@/core/components/ImportForm";
import { Notice } from "@/core/components/Notice";
import { PageHeader } from "@/core/components/PageHeader";
import { Panel } from "@/core/components/Panel";
import { METHOD_LABELS, QUALITY_LABELS } from "@/core/models/match";
import { cn } from "@/core/utils/cn";
import { useBookmarks } from "@/features/bookmarks/viewmodels/useBookmarks";
import { notify } from "@/features/presentation/viewmodels/presentationStore";
import { OutputActions } from "@/features/presentation/views/OutputActions";
import { readingClasses } from "@/features/settings/models/reading";
import { useReadingPreferences } from "@/features/settings/viewmodels/useReadingPreferences";
import { ReadingSettings } from "@/features/settings/views/ReadingSettings";
import { BOOK_IMPORT_ACCEPT, MAX_PASSAGE_PARAGRAPHS } from "../models/book";
import { openBook, useBookLibrary, useBookSearch, type BookLibraryViewModel } from "../viewmodels/useBookLibrary";
import { copyText } from "@/core/utils/clipboard";

export function BooksView() {
  const library = useBookLibrary();
  const reading = library.bookId !== null;
  return (
    <div className="@container flex flex-col gap-4">
      <PageHeader
        title="Books"
        description="Read and search public-domain books and the DRM-free texts you import. Only indexed books can be matched."
        actions={<GuideLink href="/guide#books" />}
      />
      <div className="grid grid-cols-[minmax(0,1fr)] gap-4 @4xl:grid-cols-[22rem_minmax(0,1fr)]">
        <div className={cn("flex min-w-0 flex-col gap-4", reading && "hidden @4xl:flex")}>
          <LibraryPanel library={library} />
          <SearchPanel library={library} />
          <ImportPanel library={library} />
        </div>
        <div className={cn("min-w-0", !reading && "hidden @4xl:block")}>
          <ReaderPanel library={library} />
        </div>
      </div>
    </div>
  );
}

function LibraryPanel({ library }: { library: BookLibraryViewModel }) {
  const { books } = library;
  return (
    <Panel title="Library" description={library.desktop ? undefined : "Showing bundled books. Imported books need the desktop app."}>
      {books.state === "loading" ? <p className="text-sm text-fg-muted" role="status">Loading…</p> : null}
      {books.state === "error" ? <Notice tone="warning">{books.message}</Notice> : null}
      {books.state === "ready" ? (
        <ul className="flex flex-col gap-0.5">
          {books.value.map((book) => (
            <li key={book.id}>
              <button
                type="button"
                aria-current={library.bookId === book.id ? "true" : undefined}
                onClick={() => library.open(book.id)}
                className={cn(
                  "flex w-full flex-col rounded-control px-3 py-2 text-left hover:bg-sunken",
                  library.bookId === book.id && "bg-accent-soft hover:bg-accent-soft",
                )}
              >
                <span className="font-bold text-fg">{book.title}</span>
                <span className="text-xs text-fg-muted">
                  {book.author} · {book.chapterCount} chapters · {book.source === "imported" ? "Imported" : "Bundled"}
                </span>
              </button>
            </li>
          ))}
        </ul>
      ) : null}
    </Panel>
  );
}

function SearchPanel({ library }: { library: BookLibraryViewModel }) {
  const search = useBookSearch();
  const [scoped, setScoped] = useState(false);
  const { result } = search;
  const scope = scoped ? library.bookId : null;

  return (
    <Panel title="Find a passage" description="A sentence or phrase you remember. Matches come only from indexed books.">
      <form
        role="search"
        className="flex flex-col gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          void search.submit(scope);
        }}
      >
        <div className="flex gap-2">
          <label className="sr-only" htmlFor="book-search">
            Search book passages
          </label>
          <input
            id="book-search"
            type="search"
            maxLength={500}
            value={search.query}
            onChange={(e) => search.setQuery(e.target.value)}
            placeholder="“the madman is the man who has lost everything except his reason”"
            className="min-h-10 min-w-0 flex-1 rounded-control border border-line-strong bg-surface px-3 text-sm text-fg"
          />
          <IconButton icon={Search} label="Search" type="submit" variant="primary" disabled={!search.query.trim()} />
        </div>
        {library.current ? (
          <label className="flex items-center gap-2 text-sm text-fg">
            <input type="checkbox" className="size-4 accent-[var(--vx-accent)]" checked={scoped} onChange={(e) => setScoped(e.target.checked)} />
            Only in {library.current.book.title}
          </label>
        ) : null}
      </form>
      <div className="mt-3 flex flex-col gap-2" aria-live="polite">
        {result.state === "unavailable" ? (
          <Notice title="Search needs the desktop app">Passage search runs in Voxlumeo&apos;s native matcher. You can still read bundled books here.</Notice>
        ) : null}
        {result.state === "loading" ? <p className="text-sm text-fg-muted">Searching…</p> : null}
        {result.state === "error" ? <Notice tone="warning">{result.message}</Notice> : null}
        {result.state === "done" ? (
          result.hits.length === 0 ? (
            <EmptyState icon={BookOpen} title="No matching passage">
              Nothing in your indexed books matches closely enough. The quote may come from a book that is not in your
              library. Import an authorized edition to search it.
            </EmptyState>
          ) : (
            <>
              {result.hits.map((hit) => (
                <div key={`${hit.bookId}.${hit.chapter}.${hit.paragraph}`} className="rounded-control border border-line p-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <p className="font-bold text-fg">{hit.title}</p>
                    <Badge tone={hit.quality === "strong" ? "discovery" : "neutral"}>
                      {METHOD_LABELS[hit.method]} · {QUALITY_LABELS[hit.quality]}
                    </Badge>
                  </div>
                  <p className="text-xs text-fg-muted">
                    {hit.author} · {hit.chapterTitle}, ¶ {hit.paragraph + 1}
                  </p>
                  <p className="mt-1 line-clamp-4 text-sm text-fg-muted">
                    <HighlightedText text={hit.excerpt} ranges={hit.highlights} />
                  </p>
                  <Button size="sm" variant="ghost" className="mt-1 -ml-2" onClick={() => openBook(hit.bookId, hit.chapter, hit.paragraph)}>
                    Open in reader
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

function ImportPanel({ library }: { library: BookLibraryViewModel }) {
  return (
    <Panel title="Import a book" description="Plain text or a DRM-free EPUB. It is indexed and stored on this device only.">
      {library.desktop ? null : <Notice className="mb-3">Importing needs the Voxlumeo desktop app.</Notice>}
      <ImportForm
        accept={BOOK_IMPORT_ACCEPT}
        formats="TXT or EPUB"
        rightsText="I have the right to use this text, including showing excerpts to an audience if I present them. It is not DRM-protected."
        status={library.importer.status}
        disabled={!library.desktop}
        onSubmit={library.importer.submit}
      />
      <p className="mt-3 text-xs text-fg-muted">PDF files are not supported yet. Copy the text into a .txt file instead.</p>
    </Panel>
  );
}

function ReaderPanel({ library }: { library: BookLibraryViewModel }) {
  const [prefs] = useReadingPreferences();
  const bookmarks = useBookmarks("book");
  const listRef = useRef<HTMLOListElement>(null);
  const [confirmRemove, setConfirmRemove] = useState(false);
  const [removeError, setRemoveError] = useState<string | null>(null);
  const { view, current, selection, focus, consumeFocus } = library;

  useEffect(() => {
    if (!current || focus === null) return;
    listRef.current?.querySelector<HTMLElement>(`[data-paragraph="${focus}"]`)?.scrollIntoView({ block: "center" });
    consumeFocus();
  }, [current, focus, consumeFocus]);

  if (!view) {
    return (
      <Panel title="Reader" hideTitle className="h-full">
        <EmptyState icon={Library} title="Choose a book">
          Open a book from the library, or search for a passage you remember.
        </EmptyState>
      </Panel>
    );
  }
  if (view.state !== "ready" || !current) {
    return (
      <Panel title="Reader" hideTitle>
        {view.state === "error" ? <Notice tone="warning">{view.message}</Notice> : <p className="text-sm text-fg-muted" role="status">Loading…</p>}
      </Panel>
    );
  }

  const { book, chapter } = current;
  const target = selection ? { kind: "book" as const, bookId: book.id, chapter, paragraph: selection.start } : null;
  const marked = target ? bookmarks.has(target) : false;

  async function copy() {
    if (await copyText(library.selectedText())) notify(`Copied ${library.label}.`);
    else notify("Copy didn't work here. Select the text and press ⌘C.", "warning");
  }

  return (
    <Panel
      title={book.title}
      description={[book.author, book.translator ? `trans. ${book.translator}` : null, book.year].filter(Boolean).join(" · ")}
      actions={
        <Button size="sm" variant="ghost" icon={ChevronLeft} className="@4xl:hidden" onClick={library.close}>
          Library
        </Button>
      }
      bodyClassName="gap-4"
    >
      <div className="flex flex-wrap items-end gap-2">
        <label className="flex min-w-40 flex-1 flex-col gap-1 text-xs font-bold text-fg-muted">
          Chapter
          <Select
            className="@lg:w-full"
            value={String(chapter)}
            onChange={(e) => library.goToChapter(Number(e.target.value))}
            options={current.chapterTitles.map((t, i) => ({ value: String(i), label: t || `Chapter ${i + 1}` }))}
          />
        </label>
        <div className="flex gap-1">
          <IconButton icon={ChevronLeft} label="Previous chapter" disabled={chapter === 0} onClick={() => library.goToChapter(chapter - 1)} />
          <IconButton
            icon={ChevronRight}
            label="Next chapter"
            disabled={chapter >= current.chapterTitles.length - 1}
            onClick={() => library.goToChapter(chapter + 1)}
          />
        </div>
      </div>
      <ReadingSettings />
      <article aria-label={current.title} className="mx-auto w-full">
        <h2 className="mb-3 text-xl font-extrabold text-fg">{current.title}</h2>
        <p className="sr-only">Select a paragraph to present or bookmark it. Shift-select to choose up to {MAX_PASSAGE_PARAGRAPHS}.</p>
        <ol ref={listRef} className={cn("mx-auto flex flex-col gap-2", readingClasses(prefs))}>
          {current.paragraphs.map((text, i) => {
            const selected = selection !== null && i >= selection.start && i <= selection.end;
            return (
              <li key={i} data-paragraph={i}>
                <button
                  type="button"
                  aria-pressed={selected}
                  onClick={(e) => library.select(i, e.shiftKey)}
                  className={cn(
                    "w-full rounded-control px-2 py-1 text-left text-fg hover:bg-sunken",
                    selected && "bg-accent-soft hover:bg-accent-soft",
                  )}
                >
                  <span className="sr-only">Paragraph {i + 1}. </span>
                  {text}
                </button>
              </li>
            );
          })}
        </ol>
        <p className="mt-6 text-xs text-fg-muted">
          {book.edition ? `${book.edition}. ` : ""}
          {book.rights}
        </p>
      </article>

      {selection ? (
        <div
          role="region"
          aria-label="Selected passage"
          className="sticky bottom-2 z-10 flex flex-col gap-2 rounded-card border border-line-strong bg-surface p-3 shadow-card"
        >
          <div className="flex flex-wrap items-center gap-2">
            <p className="mr-auto font-bold text-fg">{library.label}</p>
            <IconButton icon={Copy} label="Copy passage" size="sm" variant="ghost" onClick={() => void copy()} />
            <IconButton
              icon={marked ? BookmarkCheck : Bookmark}
              label={marked ? "Remove bookmark" : "Bookmark"}
              aria-pressed={marked}
              size="sm"
              variant="ghost"
              onClick={() => target && bookmarks.toggle(target, `${book.title}: ${library.label}`)}
            />
            <IconButton icon={X} label="Clear selection" size="sm" variant="ghost" onClick={library.clearSelection} />
          </div>
          <OutputActions contentRef={library.contentRef} title={`${book.title}: ${library.label}`} subtitle={book.author} />
        </div>
      ) : null}

      {bookmarks.items.some((b) => b.target.kind === "book" && b.target.bookId === book.id) ? (
        <div className="border-t border-line pt-3">
          <h3 className="mb-1 text-sm font-bold text-fg">Bookmarks in this book</h3>
          <ul className="flex flex-col gap-0.5">
            {bookmarks.items.map((b) =>
              b.target.kind === "book" && b.target.bookId === book.id ? (
                <li key={b.id} className="flex items-center gap-1">
                  <button
                    type="button"
                    className="min-h-9 flex-1 rounded-control px-2 text-left text-sm text-fg hover:bg-sunken"
                    onClick={() => {
                      const t = b.target as Extract<typeof b.target, { kind: "book" }>;
                      openBook(t.bookId, t.chapter, t.paragraph);
                    }}
                  >
                    {b.label}
                  </button>
                  <IconButton icon={Trash2} label={`Remove bookmark ${b.label}`} size="sm" variant="ghost" onClick={() => bookmarks.remove(b.id)} />
                </li>
              ) : null,
            )}
          </ul>
        </div>
      ) : null}

      {book.source === "imported" ? (
        <div className="flex flex-wrap items-center gap-2 border-t border-line pt-3">
          {confirmRemove ? (
            <>
              <span className="text-sm text-fg">Remove “{book.title}” and its index from this device?</span>
              <Button
                size="sm"
                icon={Trash2}
                onClick={async () => {
                  setRemoveError(await library.remove(book.id));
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
              Remove imported book
            </Button>
          )}
          {removeError ? <Notice tone="warning">{removeError}</Notice> : null}
        </div>
      ) : null}
    </Panel>
  );
}
