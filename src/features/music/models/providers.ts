import { z } from "zod";

/** Contracts mirrored from src-tauri/src/providers (opt-in online adapters). */

export const providerConsentSchema = z.object({
  lyricsOnline: z.boolean(),
  musicFingerprint: z.boolean(),
  /** Phase 7: identify automatically during sustained music. Needs musicFingerprint. */
  autoIdentify: z.boolean().default(false),
  /** Show licensed Bible versions from API.Bible with the user's own key. */
  onlineBible: z.boolean().default(false),
});
export type ProviderConsent = z.infer<typeof providerConsentSchema>;

export const providersSnapshotSchema = z.object({
  consent: providerConsentSchema,
  songrec: z.object({ installed: z.boolean(), location: z.string().nullable() }),
});
export type ProvidersSnapshot = z.infer<typeof providersSnapshotSchema>;

export const trackCandidateSchema = z.object({
  id: z.number().int(),
  trackName: z.string(),
  artistName: z.string(),
  albumName: z.string().nullable(),
  durationSec: z.number().nullable(),
  instrumental: z.boolean(),
  hasSynced: z.boolean(),
  hasPlain: z.boolean(),
});
export type TrackCandidate = z.infer<typeof trackCandidateSchema>;

export const timedLineSchema = z.object({ timeMs: z.number(), text: z.string() });

export const lyricsDocumentSchema = z.object({
  id: z.number().int(),
  trackName: z.string(),
  artistName: z.string(),
  albumName: z.string().nullable(),
  durationSec: z.number().nullable(),
  kind: z.enum(["synced", "plain", "instrumental", "unavailable"]),
  plain: z.string().nullable(),
  lines: z.array(timedLineSchema),
  source: z.string(),
});
export type LyricsDocument = z.infer<typeof lyricsDocumentSchema>;

export const recordingMatchSchema = z.object({
  title: z.string(),
  artist: z.string(),
  album: z.string().nullable(),
  providerOffsetSec: z.number().nullable(),
  source: z.string(),
});

export const identifyOutcomeSchema = z.discriminatedUnion("outcome", [
  recordingMatchSchema.extend({ outcome: z.literal("match"), librarySongId: z.string().nullable() }),
  z.object({ outcome: z.literal("noMatch") }),
]);
export type IdentifyOutcome = z.infer<typeof identifyOutcomeSchema>;

export function formatDuration(seconds: number | null): string | null {
  if (seconds === null || !Number.isFinite(seconds) || seconds <= 0) return null;
  const total = Math.round(seconds);
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}

export function formatTimestamp(ms: number): string {
  const total = Math.floor(ms / 1000);
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}.${String(Math.floor((ms % 1000) / 100))}`;
}

/** Plain-language availability for a search result. */
export function describeAvailability(t: Pick<TrackCandidate, "instrumental" | "hasSynced" | "hasPlain">): string {
  if (t.instrumental) return "Instrumental";
  if (t.hasSynced) return "Timed lyrics";
  if (t.hasPlain) return "Lyrics (not timed)";
  return "No lyrics";
}

function normalizeTitle(text: string): string {
  return text
    .toLowerCase()
    .normalize("NFKD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/\s*[([].*?[)\]]\s*/g, " ") // "(Live)", "[feat. …]"
    .replace(/\b(feat|ft)\.?\s.*$/, "")
    .replace(/[^a-z0-9]+/g, " ")
    .trim();
}

/**
 * The search result that best fits an identified recording, or null when
 * none plausibly matches (better to show the list than guess wrongly).
 * Title must match. When the artist is known it must match too: many songs
 * share a title ("We Pray" by John Olasupo is not Coldplay's), and wrong
 * lyrics must never be offered as the match. Lyrics and timing break ties.
 */
export function pickBestTrack(candidates: readonly TrackCandidate[], title: string, artist: string): TrackCandidate | null {
  const wantTitle = normalizeTitle(title);
  const wantArtist = normalizeTitle(artist);
  let best: { track: TrackCandidate; score: number } | null = null;
  for (const track of candidates) {
    const gotTitle = normalizeTitle(track.trackName);
    if (!wantTitle || !gotTitle) continue;
    const titleScore = gotTitle === wantTitle ? 4 : gotTitle.includes(wantTitle) || wantTitle.includes(gotTitle) ? 2 : 0;
    if (titleScore === 0) continue;
    const gotArtist = normalizeTitle(track.artistName);
    const artistScore =
      !wantArtist ? 0 : gotArtist === wantArtist ? 3 : gotArtist.includes(wantArtist) || wantArtist.includes(gotArtist) ? 2 : null;
    if (artistScore === null) continue;
    const lyricsScore = track.instrumental ? -3 : track.hasSynced ? 2 : track.hasPlain ? 1 : -3;
    const score = titleScore + artistScore + lyricsScore;
    if (!best || score > best.score) best = { track, score };
  }
  return best && best.score >= 4 ? best.track : null;
}
