import { z } from "zod";
import { invokeCommand } from "@/core/tauri/invoke";
import { songSummarySchema } from "../models/song";
import {
  identifyOutcomeSchema,
  lyricsDocumentSchema,
  providersSnapshotSchema,
  trackCandidateSchema,
  type ProviderConsent,
} from "../models/providers";

/** Opt-in online providers. Consent is also enforced natively. */
export const providerService = {
  get: () => invokeCommand("get_providers", providersSnapshotSchema),
  setConsent: (consent: ProviderConsent) => invokeCommand("set_provider_consent", providersSnapshotSchema, { consent }),
  searchLyrics: (trackName: string, artistName: string | null) =>
    invokeCommand("search_lyrics_online", z.array(trackCandidateSchema), { trackName, artistName }),
  lyrics: (id: number) => invokeCommand("get_online_lyrics", lyricsDocumentSchema, { id }),
  importLyrics: (id: number, rightsConfirmed: boolean) =>
    invokeCommand("import_online_lyrics", songSummarySchema, { id, rightsConfirmed }),
  identify: () => invokeCommand("identify_recording", identifyOutcomeSchema),
  /** Opens the user's browser (an explicit click). Voxlumeo reads nothing back. */
  openLyricsPage: (page: LyricsPage) => invokeCommand("open_lyrics_page", z.null(), { page }),
};

export type LyricsPage = { kind: "webSearch"; title: string; artist?: string | null } | { kind: "songSelect" };
