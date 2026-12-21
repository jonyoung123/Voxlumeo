"use client";

import { useCallback, useRef, useState } from "react";
import { AppError } from "@/core/errors/appError";
import { getRuntimeKind } from "@/core/tauri/runtime";
import type { ScriptureSearch } from "../models/bible";
import { searchScripture } from "../services/bibleData";

export type SearchStatus = "idle" | "loading" | "done" | "error" | "unavailable";

/** Reference and phrase search (native). Results are kept only while the page is open. */
export function useScriptureSearch(edition: string | null) {
  const [query, setQuery] = useState("");
  const [status, setStatus] = useState<SearchStatus>("idle");
  const [result, setResult] = useState<ScriptureSearch | null>(null);
  const [error, setError] = useState<string | null>(null);
  const requestId = useRef(0);

  const submit = useCallback(async () => {
    const text = query.trim();
    if (!text || !edition) return;
    if (getRuntimeKind() !== "desktop") {
      setStatus("unavailable");
      return;
    }
    const id = ++requestId.current;
    setStatus("loading");
    setError(null);
    try {
      const response = await searchScripture(text, edition);
      if (id !== requestId.current) return; // a newer search replaced this one
      setResult(response);
      setStatus("done");
    } catch (err) {
      if (id !== requestId.current) return;
      setError(AppError.from(err).message);
      setStatus("error");
    }
  }, [query, edition]);

  const clear = useCallback(() => {
    requestId.current += 1;
    setQuery("");
    setResult(null);
    setStatus("idle");
  }, []);

  return { query, setQuery, status, result, error, submit, clear };
}
