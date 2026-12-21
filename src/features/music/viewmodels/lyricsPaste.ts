import { AppError } from "@/core/errors/appError";
import { getRuntimeKind } from "@/core/tauri/runtime";
import { createStore } from "@/core/utils/createStore";
import { providerService, type LyricsPage } from "../services/providerService";

/**
 * "Paste lyrics" requests from elsewhere on the Music screen (an empty
 * search, a failed online lookup), so the paste form opens with the title
 * and artist already filled in.
 */
export interface LyricsPasteRequest {
  title: string;
  artist: string;
  nonce: number;
}

export const lyricsPasteStore = createStore<LyricsPasteRequest>({ title: "", artist: "", nonce: 0 });

export function requestLyricsPaste(title: string, artist = ""): void {
  lyricsPasteStore.setState((s) => ({ title: title.trim(), artist: artist.trim(), nonce: s.nonce + 1 }));
}

/** Open a page in the browser; returns an error message or null. */
export async function openLyricsPage(page: LyricsPage): Promise<string | null> {
  if (getRuntimeKind() !== "desktop") return "Opening the browser needs the Voxlumeo desktop app.";
  try {
    await providerService.openLyricsPage(page);
    return null;
  } catch (error) {
    return AppError.from(error).message;
  }
}
