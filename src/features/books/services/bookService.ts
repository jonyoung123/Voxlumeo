import { z } from "zod";
import { AppError } from "@/core/errors/appError";
import { invokeCommand, invokeUpload } from "@/core/tauri/invoke";
import { getRuntimeKind } from "@/core/tauri/runtime";
import { uploadHeaders, type UploadInput } from "@/core/tauri/upload";
import {
  bookChapterViewSchema,
  bookDocSchema,
  bookHitSchema,
  bookManifestSchema,
  bookMetaSchema,
  chapterViewFromDoc,
  type BookChapterView,
  type BookDoc,
  type BookMeta,
} from "../models/book";

/**
 * Book library service. Desktop: the native library (bundled + imported,
 * passage search, import). Browser preview: bundled public-domain books read
 * as static files; search and import need the desktop app.
 */
const desktop = () => getRuntimeKind() === "desktop";
const unavailable = () =>
  new AppError({ code: "content_unavailable", message: "This book could not be loaded.", retryable: true });

let manifest: Promise<BookMeta[]> | null = null;
const docs = new Map<string, Promise<BookDoc>>();
const MAX_DOCS = 3;

function staticJson<T>(url: string, schema: z.ZodType<T>): Promise<T> {
  return fetch(url)
    .then((r) => {
      if (!r.ok) throw new Error(String(r.status));
      return r.json();
    })
    .then((json) => schema.parse(json));
}

function bundledManifest() {
  manifest ??= staticJson("/data/books/manifest.json", bookManifestSchema)
    .then((m) => m.books)
    .catch(() => {
      manifest = null;
      throw unavailable();
    });
  return manifest;
}

function bundledDoc(id: string) {
  if (!/^[a-z0-9-]{1,64}$/.test(id)) return Promise.reject(unavailable());
  let doc = docs.get(id);
  if (!doc) {
    doc = staticJson(`/data/books/${id}.json`, bookDocSchema).catch(() => {
      docs.delete(id);
      throw unavailable();
    });
    docs.set(id, doc);
    while (docs.size > MAX_DOCS) docs.delete(docs.keys().next().value as string);
  }
  return doc;
}

export const bookService = {
  list: (): Promise<BookMeta[]> => (desktop() ? invokeCommand("list_books", z.array(bookMetaSchema)) : bundledManifest()),
  chapter: async (id: string, chapter: number): Promise<BookChapterView> => {
    if (desktop()) return invokeCommand("get_book_chapter", bookChapterViewSchema, { id, chapter });
    const view = chapterViewFromDoc(await bundledDoc(id), chapter);
    if (!view) throw new AppError({ code: "not_found", message: "That chapter does not exist.", retryable: false });
    return view;
  },
  search: (query: string, bookId: string | null) =>
    invokeCommand("search_book_passages", z.array(bookHitSchema), { query, bookId }),
  import: (input: UploadInput) => invokeUpload("import_book", bookMetaSchema, input.bytes, uploadHeaders(input)),
  remove: (id: string) => invokeCommand("remove_book", z.null(), { id }),
};
