"use client";

import { useCallback, useState } from "react";
import { AppError } from "@/core/errors/appError";
import { MAX_UPLOAD_BYTES, type UploadInput } from "@/core/tauri/upload";

export interface ImportRequest {
  file: File;
  title: string;
  author: string;
  rightsConfirmed: boolean;
}

export type ImportStatus = { state: "idle" } | { state: "busy" } | { state: "done"; message: string } | { state: "error"; message: string };

/** Read a chosen file and hand it to a native import. One import at a time. */
export function useImport<T>(run: (input: UploadInput) => Promise<T>, onDone: (value: T) => string) {
  const [status, setStatus] = useState<ImportStatus>({ state: "idle" });

  const submit = useCallback(
    async ({ file, title, author, rightsConfirmed }: ImportRequest) => {
      if (!rightsConfirmed) {
        setStatus({ state: "error", message: "Confirm you have the right to use this text first." });
        return false;
      }
      if (file.size > MAX_UPLOAD_BYTES) {
        setStatus({ state: "error", message: "That file is larger than 20 MB." });
        return false;
      }
      setStatus({ state: "busy" });
      try {
        const bytes = new Uint8Array(await file.arrayBuffer());
        const value = await run({ fileName: file.name, bytes, title, author, rightsConfirmed });
        setStatus({ state: "done", message: onDone(value) });
        return true;
      } catch (error) {
        setStatus({ state: "error", message: AppError.from(error).message });
        return false;
      }
    },
    [run, onDone],
  );

  return { status, submit, reset: () => setStatus({ state: "idle" }) };
}
