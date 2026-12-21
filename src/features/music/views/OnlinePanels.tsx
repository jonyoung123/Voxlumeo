"use client";

import { useCallback, useEffect, useId, useRef, useState } from "react";
import { AudioLines, Eye, Globe, Library, Plus, Search } from "lucide-react";
import Link from "next/link";
import { Badge } from "@/core/components/Badge";
import { Button } from "@/core/components/Button";
import { EmptyState } from "@/core/components/EmptyState";
import { FindLyricsElsewhere } from "./AddLyricsPanel";
import { Notice } from "@/core/components/Notice";
import { Panel } from "@/core/components/Panel";
import { Switch } from "@/core/components/Switch";
import { useStore } from "@/core/utils/createStore";
import { useAudio } from "@/features/audio-listener/viewmodels/audioStore";
import { previewContent } from "@/features/presentation/viewmodels/presentationStore";
import {
  describeAvailability,
  pickBestTrack,
  formatDuration,
  formatTimestamp,
  type LyricsDocument,
  type TrackCandidate,
} from "../models/providers";
import type { SongSummary } from "../models/song";
import { providerService } from "../services/providerService";
import { lyricsLookupStore, requestLyricsLookup } from "../viewmodels/lyricsLookup";
import { useAction, useProviders } from "../viewmodels/useProviders";

const inputClass = "min-h-10 min-w-0 flex-1 rounded-control border border-line-strong bg-surface px-3 text-sm text-fg";

function LyricsPreview({ doc, onImported }: { doc: LyricsDocument; onImported: (summary: SongSummary) => void }) {
  const rightsId = useId();
  const [rights, setRights] = useState(false);
  const importer = useAction(providerService.importLyrics);
  const importable = doc.kind === "synced" || doc.kind === "plain";
  const add = async (thenPreview: boolean) => {
    const summary = await importer.start(doc.id, rights);
    if (!summary) return;
    onImported(summary);
    if (thenPreview) await previewContent({ kind: "song", songId: summary.id });
  };
  return (
    <div className="flex flex-col gap-3 rounded-control border border-line p-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="font-bold text-fg">
          {doc.trackName} <span className="font-normal text-fg-muted">· {doc.artistName}</span>
        </p>
        <Badge tone={doc.kind === "synced" ? "discovery" : "neutral"}>
          {describeAvailability({
            instrumental: doc.kind === "instrumental",
            hasSynced: doc.kind === "synced",
            hasPlain: doc.kind === "plain",
          })}
        </Badge>
      </div>
      {doc.kind === "synced" ? (
        <ol className="max-h-72 overflow-y-auto text-sm" aria-label="Timed lyrics preview">
          {doc.lines.map((line, i) => (
            <li key={i} className="flex gap-3 py-0.5">
              <span className="w-14 shrink-0 tabular-nums text-xs text-fg-muted">{formatTimestamp(line.timeMs)}</span>
              <span className="text-fg">{line.text || "♪"}</span>
            </li>
          ))}
        </ol>
      ) : doc.kind === "plain" && doc.plain ? (
        <pre className="max-h-72 overflow-y-auto whitespace-pre-wrap font-sans text-sm text-fg">{doc.plain}</pre>
      ) : (
        <p className="text-sm text-fg-muted">
          {doc.kind === "instrumental"
            ? "This track is marked instrumental: there are no lyrics to show."
            : "No lyrics are available for this track."}
        </p>
      )}
      <p className="text-xs text-fg-muted">Lyrics from {doc.source}. Being online does not make them free to project.</p>
      {importable ? (
        <form
          className="flex flex-col gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            void add(true);
          }}
        >
          <label htmlFor={rightsId} className="flex items-start gap-2 text-sm text-fg">
            <input id={rightsId} type="checkbox" className="mt-1" checked={rights} onChange={(e) => setRights(e.target.checked)} />I have
            the right to use and display these lyrics (for example, they are public domain or covered by our licence).
          </label>
          <div className="flex flex-wrap gap-2">
            <Button type="submit" size="sm" variant="primary" icon={Eye} disabled={!rights || importer.result.state === "loading"}>
              {importer.result.state === "loading" ? "Adding…" : "Add and preview"}
            </Button>
            <Button
              type="button"
              size="sm"
              icon={Plus}
              disabled={!rights || importer.result.state === "loading"}
              onClick={() => void add(false)}
            >
              Add to my library only
            </Button>
          </div>
          <p className="text-xs text-fg-muted">Preview is private: nothing reaches the audience until you choose Go live.</p>
          {importer.result.state === "error" ? <Notice tone="warning">{importer.result.message}</Notice> : null}
        </form>
      ) : null}
    </div>
  );
}

/** Title/artist lookup on LRCLIB. Never sends audio; off until opted in. */
export function OnlineLyricsPanel({ onImported }: { onImported: (summary: SongSummary) => void }) {
  const providers = useProviders();
  const preset = useStore(lyricsLookupStore);
  const [query, setQuery] = useState({ track: preset.track, artist: preset.artist, nonce: preset.nonce });
  // Adopt a prefilled query once (render-time sync, no effect needed).
  if (preset.nonce !== query.nonce) setQuery({ track: preset.track, artist: preset.artist, nonce: preset.nonce });
  const search = useAction(providerService.searchLyrics);
  const loadLyrics = useAction(providerService.lyrics);
  const { start: startSearch } = search;
  const { start: startLyrics, reset: resetLyrics } = loadLyrics;
  const [selected, setSelected] = useState<number | null>(null);
  const [unmatched, setUnmatched] = useState(false);
  const panelRef = useRef<HTMLDivElement>(null);
  const handled = useRef(0);

  /** Search; for an identified song, also open the best match's lyrics. */
  const runSearch = useCallback(
    async (track: string, artist: string, pickBest: boolean) => {
      setSelected(null);
      setUnmatched(false);
      resetLyrics();
      const results = await startSearch(track, artist.trim() || null);
      if (!pickBest || !results) return;
      const best = pickBestTrack(results, track, artist);
      if (best) {
        setSelected(best.id);
        void startLyrics(best.id);
      } else if (results.length > 0) {
        setUnmatched(true);
      }
    },
    [resetLyrics, startLyrics, startSearch],
  );
  const submit = useCallback(() => void runSearch(query.track, query.artist, false), [query, runSearch]);

  const enabled = providers.consent?.lyricsOnline ?? false;
  // An identified song asked for its lyrics: look them up as soon as lookup is on.
  useEffect(() => {
    if (!preset.auto || !enabled || handled.current === preset.nonce) return;
    handled.current = preset.nonce;
    // Done: later visits to Music don't repeat the lookup.
    lyricsLookupStore.setState((s) => (s.nonce === preset.nonce ? { ...s, auto: false } : s));
    panelRef.current?.scrollIntoView({ block: "start" });
    void runSearch(preset.track, preset.artist, true);
  }, [preset, enabled, runSearch]);
  const pending = preset.auto && preset.track ? preset : null;

  return (
    <div ref={panelRef} className="scroll-mt-4">
      <Panel title="Look up lyrics online" description="Search LRCLIB, a free lyrics database, by title and artist.">
        {!providers.desktop ? (
          <Notice>Online lookup runs in the Voxlumeo desktop app.</Notice>
        ) : !enabled ? (
          <div className="flex flex-col gap-3">
            {pending ? (
              <Notice title={`Find lyrics for “${pending.track}”`}>
                Turn on online lookup and Voxlumeo will search for it straight away.
              </Notice>
            ) : null}
            <p className="text-sm text-fg-muted">
              Off. When you turn it on, Voxlumeo sends only the song title and artist (typed by you, or from an identified recording) to
              lrclib.net. Never audio, and nothing about what you are presenting.
            </p>
            <Switch
              label="Look up lyrics online"
              description="You can turn this off again at any time here or in Settings › Recognition."
              checked={false}
              disabled={providers.consent === null}
              onChange={(next) => void providers.setConsent({ lyricsOnline: next })}
            />
          </div>
        ) : (
          <div className="flex flex-col gap-3">
            <form
              role="search"
              aria-label="Online lyrics"
              className="flex flex-col gap-2"
              onSubmit={(e) => {
                e.preventDefault();
                submit();
              }}
            >
              <input
                aria-label="Song title"
                placeholder="Song title"
                maxLength={200}
                required
                value={query.track}
                onChange={(e) => setQuery((q) => ({ ...q, track: e.target.value }))}
                className={inputClass}
              />
              <div className="flex gap-2">
                <input
                  aria-label="Artist (optional)"
                  placeholder="Artist (optional)"
                  maxLength={200}
                  value={query.artist}
                  onChange={(e) => setQuery((q) => ({ ...q, artist: e.target.value }))}
                  className={inputClass}
                />
                <Button type="submit" icon={Search} variant="primary" disabled={!query.track.trim() || search.result.state === "loading"}>
                  Search
                </Button>
              </div>
            </form>
            <div aria-live="polite" className="flex flex-col gap-2">
              {search.result.state === "loading" ? <p className="text-sm text-fg-muted">Searching LRCLIB…</p> : null}
              {search.result.state === "error" ? <Notice tone="warning">{search.result.message}</Notice> : null}
              {unmatched ? <Notice>No result clearly matches the identified song. Choose one below, or edit the search.</Notice> : null}
              {search.result.state === "ready" && search.result.value.length === 0 ? (
                <>
                  <EmptyState icon={Globe} title="Nothing found online">
                    Check the spelling or try without the artist. Or search the web and paste the words in.
                  </EmptyState>
                  <FindLyricsElsewhere title={query.track} artist={query.artist} />
                </>
              ) : null}
              {search.result.state === "ready"
                ? search.result.value.map((t: TrackCandidate) => (
                    <div key={t.id} className="rounded-control border border-line p-2.5">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <p className="min-w-0 text-sm font-bold text-fg">
                          {t.trackName} <span className="font-normal text-fg-muted">· {t.artistName}</span>
                        </p>
                        <Badge tone={t.hasSynced ? "discovery" : "neutral"}>{describeAvailability(t)}</Badge>
                      </div>
                      <p className="text-xs text-fg-muted">{[t.albumName, formatDuration(t.durationSec)].filter(Boolean).join(" · ")}</p>
                      <Button
                        size="sm"
                        variant="ghost"
                        className="-ml-2 mt-1"
                        aria-expanded={selected === t.id}
                        onClick={() => {
                          setSelected(t.id);
                          void loadLyrics.start(t.id);
                        }}
                      >
                        Show lyrics
                      </Button>
                      {selected === t.id ? (
                        loadLyrics.result.state === "loading" ? (
                          <p className="text-sm text-fg-muted">Loading…</p>
                        ) : loadLyrics.result.state === "error" ? (
                          <Notice tone="warning">{loadLyrics.result.message}</Notice>
                        ) : loadLyrics.result.state === "ready" ? (
                          <LyricsPreview doc={loadLyrics.result.value} onImported={onImported} />
                        ) : null
                      ) : null}
                    </div>
                  ))
                : null}
            </div>
            <Button size="sm" variant="ghost" className="self-start" onClick={() => void providers.setConsent({ lyricsOnline: false })}>
              Turn off online lookup
            </Button>
          </div>
        )}
        {providers.error ? <Notice tone="warning">{providers.error}</Notice> : null}
      </Panel>
    </div>
  );
}

/** Experimental: identify a playing recording via a user-installed SongRec. */
export function IdentifyRecordingPanel({ onOpenSong }: { onOpenSong: (id: string) => void }) {
  const providers = useProviders();
  const { snapshot } = useAudio();
  const identify = useAction(providerService.identify);
  const enabled = providers.consent?.musicFingerprint ?? false;
  const installed = providers.songrec?.installed ?? false;
  const listening = snapshot.state === "listening";
  const outcome = identify.result.state === "ready" ? identify.result.value : null;
  const match = outcome?.outcome === "match" ? outcome : null;

  return (
    <Panel
      title="Identify a recording"
      description="Experimental. For recorded music only: it can't recognise live singing, humming or covers."
      actions={<Badge>Experimental</Badge>}
    >
      {!providers.desktop ? (
        <Notice>Identification runs in the Voxlumeo desktop app.</Notice>
      ) : !installed ? (
        <Notice title="SongRec is not installed">
          Voxlumeo can use SongRec, an unofficial open-source Shazam client, if you install it yourself (for example with Homebrew:{" "}
          <code>brew install songrec</code>; macOS support is unofficial). Until then, match sung words against your library or look up
          lyrics by title.
        </Notice>
      ) : !enabled ? (
        <div className="flex flex-col gap-3">
          <p className="text-sm text-fg-muted">
            Off. When you turn it on and choose Identify, Voxlumeo writes the last {10} seconds it heard to a temporary file, and SongRec
            sends an audio fingerprint of it to Shazam&apos;s servers. The file is deleted straight after. Nothing is sent automatically.
          </p>
          <Switch
            label="Identify recorded music online"
            description={`Uses SongRec at ${providers.songrec?.location ?? "?"}.`}
            checked={false}
            onChange={(next) => void providers.setConsent({ musicFingerprint: next })}
          />
        </div>
      ) : (
        <div className="flex flex-col gap-3">
          <Button
            icon={AudioLines}
            variant="primary"
            className="self-start"
            disabled={!listening || identify.result.state === "loading"}
            onClick={() => void identify.start()}
          >
            {identify.result.state === "loading" ? "Identifying…" : "Identify what's playing"}
          </Button>
          {!listening ? (
            <p className="text-sm text-fg-muted">
              Start listening in{" "}
              <Link className="font-bold text-accent-fg underline" href="/">
                Live Workspace
              </Link>{" "}
              first: identification uses audio Voxlumeo is already hearing.
            </p>
          ) : null}
          <div aria-live="polite">
            {identify.result.state === "error" ? <Notice tone="warning">{identify.result.message}</Notice> : null}
            {outcome?.outcome === "noMatch" ? (
              <Notice>No recording was recognised. Try again while the song plays clearly, or search by title.</Notice>
            ) : null}
            {match ? (
              <div className="flex flex-col gap-2 rounded-control border border-line p-3">
                <p className="font-bold text-fg">
                  {match.title} <span className="font-normal text-fg-muted">· {match.artist}</span>
                </p>
                <p className="text-xs text-fg-muted">{[match.album, match.source].filter(Boolean).join(" · ")}</p>
                <div className="flex flex-wrap gap-2">
                  {match.librarySongId ? (
                    <Button size="sm" icon={Library} onClick={() => onOpenSong(match.librarySongId as string)}>
                      Open in library
                    </Button>
                  ) : null}
                  <Button size="sm" icon={Search} onClick={() => requestLyricsLookup(match.title, match.artist)}>
                    Look up its lyrics
                  </Button>
                </div>
              </div>
            ) : null}
          </div>
          <Button size="sm" variant="ghost" className="self-start" onClick={() => void providers.setConsent({ musicFingerprint: false })}>
            Turn off identification
          </Button>
        </div>
      )}
    </Panel>
  );
}
