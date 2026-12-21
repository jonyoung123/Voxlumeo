import type { z } from "zod";
import { AppError } from "@/core/errors/appError";
import { invokeCommand } from "@/core/tauri/invoke";
import {
  bookFileSchema,
  booksFileSchema,
  editionsFileSchema,
  scriptureSearchSchema,
  type BibleBook,
  type Edition,
} from "../models/bible";

/** Bounded in-memory cache of parsed static files (books are ~5–250 KB). */
const MAX_CACHED = 24;
const cache = new Map<string, Promise<unknown>>();

function fetchJson<S extends z.ZodType>(url: string, schema: S): Promise<z.infer<S>> {
  const hit = cache.get(url);
  if (hit) {
    cache.delete(url);
    cache.set(url, hit);
    return hit as Promise<z.infer<S>>;
  }
  const request = fetch(url)
    .then((response) => {
      if (!response.ok) throw new Error(String(response.status));
      return response.json();
    })
    .then((json) => schema.parse(json))
    .catch(() => {
      cache.delete(url);
      throw new AppError({
        code: "content_unavailable",
        message: "This Bible text could not be loaded. It may be missing from this build.",
        retryable: true,
      });
    });
  cache.set(url, request);
  while (cache.size > MAX_CACHED) cache.delete(cache.keys().next().value as string);
  return request;
}

const safe = (part: string) => /^[A-Za-z0-9-]{1,16}$/.test(part);

export const bibleData = {
  editions: (): Promise<Edition[]> => fetchJson("/data/bibles/editions.json", editionsFileSchema).then((f) => f.editions),
  books: (): Promise<BibleBook[]> => fetchJson("/data/bibles/books.json", booksFileSchema).then((f) => f.books),
  book: (edition: string, code: string): Promise<string[][]> => {
    if (!safe(edition) || !safe(code)) return Promise.reject(new AppError({ code: "invalid_input", message: "Unknown book.", retryable: false }));
    return fetchJson(`/data/bibles/${edition}/${code}.json`, bookFileSchema).then((f) => f.c);
  },
};

/** Native reference + phrase search (desktop only). */
export function searchScripture(query: string, edition: string) {
  return invokeCommand("search_scripture", scriptureSearchSchema, { query, edition, limit: 8 });
}
