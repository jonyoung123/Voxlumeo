"use client";

import { useEffect, useId, useRef, useState } from "react";
import { ClipboardPaste, ExternalLink, Globe, Plus } from "lucide-react";
import { Button } from "@/core/components/Button";
import { ImportForm } from "@/core/components/ImportForm";
import { Notice } from "@/core/components/Notice";
import { Panel } from "@/core/components/Panel";
import { SegmentedControl } from "@/core/components/SegmentedControl";
import { useStore } from "@/core/utils/createStore";
import { MAX_PASTED_LYRICS, PASTED_LYRICS_FILE, SONG_IMPORT_ACCEPT } from "../models/song";
import { lyricsPasteStore, openLyricsPage, requestLyricsPaste } from "../viewmodels/lyricsPaste";
import type { SongLibraryViewModel } from "../viewmodels/useSongLibrary";

const RIGHTS_TEXT = "I have the right to use these lyrics, including showing them to an audience if I present them.";
const MODES = [
  { value: "paste", label: "Paste" },
  { value: "file", label: "File" },
] as const;
type Mode = (typeof MODES)[number]["value"];

/** "Search the web" and "Paste lyrics" for when a song isn't found. */
export function FindLyricsElsewhere({ title, artist = "" }: { title: string; artist?: string }) {
  const [message, setMessage] = useState<string | null>(null);
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap gap-2">
        <Button
          size="sm"
          icon={Globe}
          disabled={!title.trim()}
          onClick={async () => {
            setMessage(await openLyricsPage({ kind: "webSearch", title, artist: artist || null }));
            requestLyricsPaste(title, artist);
          }}
        >
          Search the web
        </Button>
        <Button size="sm" variant="ghost" icon={ClipboardPaste} onClick={() => requestLyricsPaste(title, artist)}>
          Paste lyrics
        </Button>
      </div>
      {message ? <Notice tone="warning">{message}</Notice> : null}
    </div>
  );
}

export function AddLyricsPanel({ library }: { library: SongLibraryViewModel }) {
  const request = useStore(lyricsPasteStore);
  const [mode, setMode] = useState<Mode>("paste");
  const [seen, setSeen] = useState(request.nonce);
  const [title, setTitle] = useState("");
  const [artist, setArtist] = useState("");
  const [text, setText] = useState("");
  const [rights, setRights] = useState(false);
  const [browserMessage, setBrowserMessage] = useState<{ tone: "info" | "warning"; text: string } | null>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  const textRef = useRef<HTMLTextAreaElement>(null);
  const id = useId();
  const status = library.importer.status;
  const busy = status.state === "busy";
  const disabled = !library.desktop || busy;

  // A "Paste lyrics" request from elsewhere: switch to Paste and prefill.
  if (request.nonce !== seen) {
    setSeen(request.nonce);
    setMode("paste");
    if (request.title) setTitle(request.title);
    if (request.artist) setArtist(request.artist);
  }
  useEffect(() => {
    if (request.nonce === 0) return;
    panelRef.current?.scrollIntoView?.({ block: "nearest", behavior: "smooth" });
    textRef.current?.focus({ preventScroll: true });
  }, [request.nonce]);

  const field = "min-h-10 w-full rounded-control border border-line-strong bg-surface px-3 text-sm font-normal text-fg";

  return (
    <div ref={panelRef}>
      <Panel title="Add lyrics" description="Paste the words or import a file. Stays on this device." bodyClassName="gap-3">
        {library.desktop ? null : <Notice>Adding lyrics needs the Voxlumeo desktop app.</Notice>}
        <SegmentedControl label="How to add lyrics" hideLabel options={MODES} value={mode} onChange={setMode} />

        {mode === "paste" ? (
          <form
            className="flex flex-col gap-3"
            onSubmit={async (e) => {
              e.preventDefault();
              const file = new File([text], PASTED_LYRICS_FILE, { type: "text/plain" });
              if (await library.importer.submit({ file, title, author: artist, rightsConfirmed: rights })) {
                setTitle("");
                setArtist("");
                setText("");
                setRights(false);
                setBrowserMessage(null);
              }
            }}
          >
            <div className="grid gap-3 @md:grid-cols-2">
              <label className="flex flex-col gap-1 text-sm font-bold text-fg">
                Title
                <input className={field} value={title} maxLength={200} disabled={disabled} onChange={(e) => setTitle(e.target.value)} />
              </label>
              <label className="flex flex-col gap-1 text-sm font-bold text-fg">
                Artist or writer <span className="font-normal text-fg-muted">(optional)</span>
                <input className={field} value={artist} maxLength={200} disabled={disabled} onChange={(e) => setArtist(e.target.value)} />
              </label>
            </div>
            <div>
              <Button
                size="sm"
                variant="ghost"
                icon={Globe}
                className="-ml-2"
                disabled={!library.desktop || !title.trim()}
                onClick={async () => {
                  const error = await openLyricsPage({ kind: "webSearch", title, artist: artist || null });
                  setBrowserMessage(
                    error
                      ? { tone: "warning", text: error }
                      : { tone: "info", text: "Opened in your browser. Copy the words from a source you trust and paste them below." },
                  );
                }}
              >
                Search the web for these lyrics
              </Button>
              {browserMessage ? (
                <Notice tone={browserMessage.tone} className="mt-1">
                  {browserMessage.text}
                  {browserMessage.tone === "info" ? " Check every line: AI summaries and lyric sites can be wrong." : null}
                </Notice>
              ) : null}
            </div>
            <label className="flex flex-col gap-1 text-sm font-bold text-fg" htmlFor={`${id}-lyrics`}>
              Lyrics
              <span id={`${id}-hint`} className="font-normal text-fg-muted">
                Leave a blank line between verses. Lines like “Verse 1” or “Chorus” become section names. SongSelect lyrics can be pasted as they are.
              </span>
            </label>
            <textarea
              id={`${id}-lyrics`}
              ref={textRef}
              aria-describedby={`${id}-hint`}
              value={text}
              maxLength={MAX_PASTED_LYRICS}
              disabled={disabled}
              onChange={(e) => setText(e.target.value)}
              rows={10}
              placeholder={"Verse 1\nFirst line of the verse\nSecond line\n\nChorus\nFirst line of the chorus"}
              className="w-full rounded-control border border-line-strong bg-surface p-3 font-mono text-sm text-fg"
            />
            <label className="flex items-start gap-2 text-sm text-fg">
              <input
                type="checkbox"
                className="mt-1 size-4 accent-[var(--vx-accent)]"
                checked={rights}
                disabled={disabled}
                onChange={(e) => setRights(e.target.checked)}
              />
              <span>{RIGHTS_TEXT}</span>
            </label>
            <Button type="submit" variant="primary" icon={Plus} disabled={disabled || !text.trim() || !rights} className="self-start">
              {busy ? "Adding…" : "Add song"}
            </Button>
            <div aria-live="polite">
              {status.state === "done" ? <Notice>{status.message}</Notice> : null}
              {status.state === "error" ? <Notice tone="warning">{status.message}</Notice> : null}
            </div>
          </form>
        ) : (
          <>
            <ImportForm
              accept={SONG_IMPORT_ACCEPT}
              formats="TXT, LRC or SongSelect .usr"
              rightsText={RIGHTS_TEXT}
              status={status}
              disabled={!library.desktop}
              onSubmit={library.importer.submit}
            />
            <div className="rounded-control border border-line p-3 text-sm text-fg-muted">
              <p className="font-bold text-fg">CCLI SongSelect</p>
              <p className="mt-1">
                If your church has a CCLI licence, download a song&apos;s lyrics from SongSelect (the “Lyrics” .txt or the SongSelect
                .usr file) and import it here. Writers, copyright and CCLI numbers come with it and show on the song&apos;s first
                slide.
              </p>
              <Button
                size="sm"
                variant="ghost"
                icon={ExternalLink}
                className="mt-1 -ml-2"
                disabled={!library.desktop}
                onClick={async () => {
                  const error = await openLyricsPage({ kind: "songSelect" });
                  if (error) setBrowserMessage({ tone: "warning", text: error });
                }}
              >
                Open SongSelect
              </Button>
              {browserMessage?.tone === "warning" ? <Notice tone="warning">{browserMessage.text}</Notice> : null}
            </div>
          </>
        )}
      </Panel>
    </div>
  );
}
