"use client";

import { useId, useState } from "react";
import { Check, ListEnd, RotateCcw } from "lucide-react";
import { Button } from "@/core/components/Button";
import { Select } from "@/core/components/FormControls";
import { cn } from "@/core/utils/cn";
import { MAX_EDITED_LINE_CHARS, MAX_EDITED_LINES, baseRef, type PresentableContent, type ScriptureRef } from "../models/program";
import { previewContent } from "../viewmodels/presentationStore";
import { MAX_PREVIEW_VERSES, useReferenceEditor } from "../viewmodels/useReferenceEditor";

const numberField =
  "min-h-9 w-16 rounded-control border border-line-strong bg-surface px-2 text-sm text-fg tabular-nums disabled:opacity-50";

/**
 * Change the book, chapter or verses of the Scripture in preview, e.g. when
 * the pastor named the chapter and you pick the verse. Only the private
 * preview changes; Take live is still needed.
 */
export function ReferenceEditor({ reference, disabled }: { reference: ScriptureRef; disabled?: boolean }) {
  const editor = useReferenceEditor(reference);
  const { draft, fields } = editor;
  const id = useId();
  return (
    <form
      aria-label="Change the passage in preview"
      className="flex flex-wrap items-end gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        void editor.apply();
      }}
    >
      <label className="flex min-w-32 flex-1 basis-40 flex-col gap-0.5 text-xs font-bold text-fg-muted">
        Book
        {/* Fill the label: the Select's own fixed desktop width (16rem) is wider than this column allows. */}
        <Select
          className="@lg:w-full"
          value={fields.book}
          disabled={disabled || editor.books.length === 0}
          onChange={(e) => editor.setBook(e.target.value)}
          options={
            editor.books.length
              ? editor.books.map((b) => ({ value: b.code, label: b.name }))
              : [{ value: fields.book, label: fields.book }]
          }
        />
      </label>
      <label className="flex flex-col gap-0.5 text-xs font-bold text-fg-muted" htmlFor={`${id}-chapter`}>
        Chapter
        <input
          id={`${id}-chapter`}
          type="number"
          inputMode="numeric"
          min={1}
          max={editor.chapters ?? undefined}
          value={fields.chapter}
          disabled={disabled}
          onChange={(e) => editor.setChapter(e.target.value)}
          className={numberField}
        />
      </label>
      <fieldset className="flex flex-col gap-0.5">
        <legend className="text-xs font-bold text-fg-muted">
          Verses{editor.verses ? <span className="font-normal"> (of {editor.verses})</span> : null}
        </legend>
        <div className="flex items-center gap-1">
          <input
            aria-label="First verse"
            type="number"
            inputMode="numeric"
            min={1}
            max={editor.verses ?? undefined}
            value={fields.verseStart}
            disabled={disabled}
            onChange={(e) => editor.setVerseStart(e.target.value)}
            className={numberField}
          />
          <span aria-hidden className="text-fg-muted">
            –
          </span>
          <input
            aria-label="Last verse"
            type="number"
            inputMode="numeric"
            min={draft.verseStart}
            max={Math.min(editor.verses ?? Number.MAX_SAFE_INTEGER, draft.verseStart + MAX_PREVIEW_VERSES - 1)}
            value={fields.verseEnd}
            disabled={disabled}
            onChange={(e) => editor.setVerseEnd(e.target.value)}
            className={numberField}
          />
        </div>
      </fieldset>
      <Button
        type="button"
        size="sm"
        variant="ghost"
        icon={ListEnd}
        disabled={disabled || !editor.verses || draft.verseEnd >= editor.verses}
        title={`Up to ${MAX_PREVIEW_VERSES} verses`}
        onClick={editor.toEndOfChapter}
      >
        To end
      </Button>
      <Button type="submit" size="sm" variant="primary" icon={Check} disabled={disabled || !editor.changed}>
        Show
      </Button>
      <p className="basis-full text-xs text-fg-muted" aria-live="polite">
        Shows {editor.books.find((b) => b.code === draft.book)?.name ?? draft.book} {draft.chapter}:{draft.verseStart}
        {draft.verseEnd > draft.verseStart ? `–${draft.verseEnd}` : ""} in preview. The audience sees nothing until Take live.
      </p>
    </form>
  );
}

/**
 * Edit the words in preview (a typo, a shorter line). One box per block;
 * each line of a box is a line on screen. Applying re-checks the text
 * natively and only changes the private preview.
 */
export function WordingEditor({
  content,
  blockIndex,
  disabled,
  onDone,
}: {
  content: PresentableContent;
  blockIndex: number;
  disabled?: boolean;
  onDone: () => void;
}) {
  const [texts, setTexts] = useState(() => content.blocks.map((b) => b.lines.join("\n")));
  const edited = content.contentRef.kind === "edited";
  const changed = texts.some((t, i) => t !== content.blocks[i]?.lines.join("\n"));
  const lines = texts.map((t) => t.split("\n").map((l) => l.trim()).filter(Boolean));
  const problem = lines.some((l) => l.length === 0)
    ? "Every block needs at least one line."
    : lines.some((l) => l.length > MAX_EDITED_LINES || l.some((line) => line.length > MAX_EDITED_LINE_CHARS))
      ? `Keep each block to ${MAX_EDITED_LINES} lines of ${MAX_EDITED_LINE_CHARS} characters.`
      : null;

  return (
    <form
      aria-label="Edit the wording in preview"
      className="flex flex-col gap-2"
      onSubmit={async (e) => {
        e.preventDefault();
        if (problem) return;
        if (await previewContent({ kind: "edited", base: baseRef(content.contentRef), blocks: lines }, blockIndex)) onDone();
      }}
    >
      <p className="text-xs text-fg-muted">
        Edit the words before taking them live. Each line here is a line on screen. The reference line stays as it is.
      </p>
      <ol className="flex max-h-72 flex-col gap-2 overflow-y-auto pr-1">
        {content.blocks.map((block, i) => (
          <li key={i}>
            <label className="flex flex-col gap-0.5 text-xs font-bold text-fg-muted">
              {block.label}
              <textarea
                value={texts[i]}
                disabled={disabled}
                rows={Math.min(4, Math.max(2, block.lines.length))}
                onChange={(e) => setTexts((all) => all.map((t, j) => (j === i ? e.target.value : t)))}
                className={cn(
                  "w-full rounded-control border border-line-strong bg-surface p-2 text-sm font-normal text-fg",
                  i === blockIndex && "border-accent",
                )}
              />
            </label>
          </li>
        ))}
      </ol>
      {problem ? <p className="text-xs text-warning-fg">{problem}</p> : null}
      <div className="flex flex-wrap gap-2">
        <Button type="submit" size="sm" variant="primary" icon={Check} disabled={disabled || !changed || Boolean(problem)}>
          Use this wording
        </Button>
        {edited ? (
          <Button
            type="button"
            size="sm"
            variant="ghost"
            icon={RotateCcw}
            disabled={disabled}
            onClick={async () => {
              if (await previewContent(baseRef(content.contentRef), blockIndex)) onDone();
            }}
          >
            Original wording
          </Button>
        ) : null}
        <Button type="button" size="sm" variant="ghost" onClick={onDone}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
