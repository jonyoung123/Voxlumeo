"use client";

import { useId, useRef, useState } from "react";
import { Upload } from "lucide-react";
import { Button } from "@/core/components/Button";
import { Notice } from "@/core/components/Notice";
import type { ImportRequest, ImportStatus } from "@/core/viewmodels/useImport";

export interface ImportFormProps {
  accept: string;
  /** e.g. "TXT or LRC". */
  formats: string;
  rightsText: string;
  status: ImportStatus;
  disabled?: boolean;
  onSubmit: (request: ImportRequest) => Promise<boolean>;
}

/**
 * Pick a local file and confirm rights. Files are read into memory and sent
 * as bytes; nothing is uploaded off the device.
 */
export function ImportForm({ accept, formats, rightsText, status, disabled, onSubmit }: ImportFormProps) {
  const id = useId();
  const formRef = useRef<HTMLFormElement>(null);
  const [file, setFile] = useState<File | null>(null);
  const [title, setTitle] = useState("");
  const [author, setAuthor] = useState("");
  const [rights, setRights] = useState(false);
  const busy = status.state === "busy";
  const field = "min-h-10 w-full rounded-control border border-line-strong bg-surface px-3 text-sm text-fg";

  return (
    <form
      ref={formRef}
      className="flex flex-col gap-3"
      onSubmit={async (e) => {
        e.preventDefault();
        if (!file) return;
        if (await onSubmit({ file, title, author, rightsConfirmed: rights })) {
          formRef.current?.reset();
          setFile(null);
          setTitle("");
          setAuthor("");
          setRights(false);
        }
      }}
    >
      <label className="flex flex-col gap-1 text-sm font-bold text-fg" htmlFor={`${id}-file`}>
        File ({formats})
        <input
          id={`${id}-file`}
          type="file"
          accept={accept}
          disabled={disabled || busy}
          onChange={(e) => setFile(e.target.files?.[0] ?? null)}
          className="w-full min-w-0 text-sm font-normal text-fg-muted file:mr-3 file:min-h-9 file:rounded-button file:border file:border-line-strong file:bg-surface file:px-3 file:font-bold file:text-fg"
        />
      </label>
      <div className="grid gap-3 @md:grid-cols-2">
        <label className="flex flex-col gap-1 text-sm font-bold text-fg">
          Title <span className="font-normal text-fg-muted">(optional)</span>
          <input className={field} value={title} maxLength={200} disabled={disabled || busy} onChange={(e) => setTitle(e.target.value)} />
        </label>
        <label className="flex flex-col gap-1 text-sm font-bold text-fg">
          Author <span className="font-normal text-fg-muted">(optional)</span>
          <input className={field} value={author} maxLength={200} disabled={disabled || busy} onChange={(e) => setAuthor(e.target.value)} />
        </label>
      </div>
      <label className="flex items-start gap-2 text-sm text-fg">
        <input
          type="checkbox"
          className="mt-1 size-4 accent-[var(--vx-accent)]"
          checked={rights}
          disabled={disabled || busy}
          onChange={(e) => setRights(e.target.checked)}
        />
        <span>{rightsText}</span>
      </label>
      <Button type="submit" variant="primary" icon={Upload} disabled={disabled || busy || !file || !rights} className="self-start">
        {busy ? "Importing…" : "Import"}
      </Button>
      <div aria-live="polite">
        {status.state === "done" ? <Notice>{status.message}</Notice> : null}
        {status.state === "error" ? <Notice tone="warning">{status.message}</Notice> : null}
      </div>
    </form>
  );
}
