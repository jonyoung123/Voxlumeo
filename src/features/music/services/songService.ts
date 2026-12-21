import { z } from "zod";
import { AppError } from "@/core/errors/appError";
import { invokeCommand, invokeUpload } from "@/core/tauri/invoke";
import { getRuntimeKind } from "@/core/tauri/runtime";
import { uploadHeaders, type UploadInput } from "@/core/tauri/upload";
import { hymnFileSchema, songHitSchema, songSchema, songSummarySchema, summarizeSong, type Song, type SongSummary } from "../models/song";

/**
 * Song library service. On desktop the native library is the single owner
 * (bundled + imported, search). The browser preview can only read the
 * bundled public-domain hymns as static files; search and import need the
 * desktop app and say so rather than faking results.
 */
let bundled: Promise<{ notice: string; songs: Song[] }> | null = null;

function bundledHymns() {
  bundled ??= fetch("/data/hymns/hymns.json")
    .then((r) => {
      if (!r.ok) throw new Error(String(r.status));
      return r.json();
    })
    .then((json) => hymnFileSchema.parse(json))
    .catch(() => {
      bundled = null;
      throw new AppError({ code: "content_unavailable", message: "The hymn library could not be loaded.", retryable: true });
    });
  return bundled;
}

const desktop = () => getRuntimeKind() === "desktop";

export const songService = {
  /** Rights notice for the bundled hymn texts (static, both runtimes). */
  bundledNotice: async (): Promise<string> => (await bundledHymns()).notice,
  list: async (): Promise<SongSummary[]> =>
    desktop() ? invokeCommand("list_songs", z.array(songSummarySchema)) : (await bundledHymns()).songs.map(summarizeSong),
  get: async (id: string): Promise<Song> => {
    if (desktop()) return invokeCommand("get_song", songSchema, { id });
    const song = (await bundledHymns()).songs.find((s) => s.id === id);
    if (!song) throw new AppError({ code: "not_found", message: "That song is not in the library.", retryable: false });
    return song;
  },
  search: (query: string) => invokeCommand("search_songs", z.array(songHitSchema), { query }),
  import: (input: UploadInput) => invokeUpload("import_song", songSummarySchema, input.bytes, uploadHeaders(input)),
  remove: (id: string) => invokeCommand("remove_song", z.null(), { id }),
};
