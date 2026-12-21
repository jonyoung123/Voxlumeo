import { createStore } from "@/core/utils/createStore";

/**
 * A request to look up lyrics for a song that was just identified, so the
 * operator never retypes its title and artist. `nonce` makes repeated
 * requests for the same song distinct; `auto` runs the search on arrival.
 */
export interface LyricsLookup {
  track: string;
  artist: string;
  nonce: number;
  auto: boolean;
}

export const lyricsLookupStore = createStore<LyricsLookup>({ track: "", artist: "", nonce: 0, auto: false });

export function requestLyricsLookup(track: string, artist: string): void {
  lyricsLookupStore.setState((s) => ({ track, artist, nonce: s.nonce + 1, auto: true }));
}
