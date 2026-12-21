import { z } from "zod";
import { highlightsSchema, matchQualitySchema, type MatchQuality } from "@/core/models/match";
import { contentKindSchema, contentRefSchema } from "@/features/presentation/models/program";
import type { ContentType, RecognitionFocus } from "./contentType";

/**
 * Contracts mirrored from the native recognition coordinator
 * (src-tauri/src/recognition). Everything here is session-only runtime
 * state: it is never persisted and is cleared when listening stops.
 */

export const candidateMethodSchema = z.enum(["recording", "reference", "exact", "partial", "approximate"]);
export type CandidateMethod = z.infer<typeof candidateMethodSchema>;
export const candidateStatusSchema = z.enum(["pending", "previewed", "queued", "live"]);
export type CandidateStatus = z.infer<typeof candidateStatusSchema>;

export const alternativeSchema = z.object({
  title: z.string(),
  excerpt: z.string(),
  quality: matchQualitySchema,
  content: contentRefSchema,
});
export type Alternative = z.infer<typeof alternativeSchema>;

export const candidateSchema = z.object({
  id: z.string(),
  sessionId: z.string(),
  kind: contentKindSchema,
  source: z.string(),
  title: z.string(),
  subtitle: z.string(),
  excerpt: z.string(),
  highlights: highlightsSchema,
  heard: z.string(),
  method: candidateMethodSchema,
  quality: matchQualitySchema,
  content: contentRefSchema,
  firstSeenMs: z.number(),
  lastSeenMs: z.number(),
  hits: z.number().int(),
  status: candidateStatusSchema,
  alternatives: z.array(alternativeSchema),
});
export type Candidate = z.infer<typeof candidateSchema>;

export const suggestionsSnapshotSchema = z.object({
  sessionId: z.string().nullable(),
  candidates: z.array(candidateSchema),
});
export type SuggestionsSnapshot = z.infer<typeof suggestionsSnapshotSchema>;

export const segmentSchema = z.object({
  id: z.number().int(),
  text: z.string(),
  startMs: z.number(),
  endMs: z.number(),
});
export type Segment = z.infer<typeof segmentSchema>;

export const transcriptSnapshotSchema = z.object({
  sessionId: z.string().nullable(),
  segments: z.array(segmentSchema),
  partial: z.string().nullable(),
});
export type TranscriptSnapshot = z.infer<typeof transcriptSnapshotSchema>;

export const nativeFocusSchema = z.object({ music: z.boolean(), scripture: z.boolean(), books: z.boolean() });
export type NativeFocus = z.infer<typeof nativeFocusSchema>;

export const engineStateSchema = z.enum(["idle", "noModel", "loading", "ready", "failed"]);
export type EngineState = z.infer<typeof engineStateSchema>;

export const soundLabelSchema = z.enum(["silence", "speech", "music", "singing", "mixed", "uncertain"]);
export type SoundLabel = z.infer<typeof soundLabelSchema>;
export const classifierKindSchema = z.enum(["estimate", "yamnet"]);
export type ClassifierKind = z.infer<typeof classifierKindSchema>;

export const soundViewSchema = z.object({
  label: soundLabelSchema,
  confidence: z.number(),
  kind: classifierKindSchema,
});
export type SoundView = z.infer<typeof soundViewSchema>;

export const recordingHeardSchema = z.object({
  title: z.string(),
  artist: z.string(),
  librarySongId: z.string().nullable(),
  atMs: z.number(),
});
export type RecordingHeard = z.infer<typeof recordingHeardSchema>;

export const autoIdentifySchema = z.object({
  enabled: z.boolean(),
  state: z.enum(["waiting", "identifying", "resting"]),
  untilMs: z.number().optional(),
  heard: recordingHeardSchema.nullable(),
  message: z.string().nullable(),
});
export type AutoIdentifyView = z.infer<typeof autoIdentifySchema>;

const AUTO_OFF: AutoIdentifyView = { enabled: false, state: "waiting", heard: null, message: null };

export const recognitionStatusSchema = z.object({
  engine: engineStateSchema,
  model: z.string().nullable(),
  message: z.string().nullable(),
  focus: nativeFocusSchema,
  edition: z.string(),
  suggestionsPaused: z.boolean(),
  backlog: z.number().int(),
  dropped: z.number().int(),
  lastLatencyMs: z.number().nullable(),
  realtimeFactor: z.number().nullable(),
  classifier: classifierKindSchema.default("estimate"),
  classifierMessage: z.string().nullable().default(null),
  sound: soundViewSchema.nullable().default(null),
  autoIdentify: autoIdentifySchema.default(AUTO_OFF),
});
export type RecognitionStatus = z.infer<typeof recognitionStatusSchema>;

export const recognitionSnapshotSchema = z.object({
  status: recognitionStatusSchema,
  transcript: transcriptSnapshotSchema,
  suggestions: suggestionsSnapshotSchema,
});
export type RecognitionSnapshot = z.infer<typeof recognitionSnapshotSchema>;

export const modelStateSchema = z.enum(["notInstalled", "downloading", "verifying", "installed", "failed"]);
export type ModelState = z.infer<typeof modelStateSchema>;

export const modelInfoSchema = z.object({
  id: z.string(),
  kind: z.enum(["speech", "soundClassifier"]).default("speech"),
  name: z.string(),
  description: z.string(),
  sizeBytes: z.number(),
  source: z.string(),
  license: z.string(),
  recommended: z.boolean(),
  state: modelStateSchema,
  receivedBytes: z.number(),
  message: z.string().nullable(),
});
export type ModelInfo = z.infer<typeof modelInfoSchema>;

export const EMPTY_TRANSCRIPT: TranscriptSnapshot = Object.freeze({ sessionId: null, segments: [], partial: null }) as TranscriptSnapshot;
export const EMPTY_SUGGESTIONS: SuggestionsSnapshot = Object.freeze({ sessionId: null, candidates: [] }) as SuggestionsSnapshot;

export function toNativeFocus(focus: RecognitionFocus): NativeFocus {
  return {
    music: focus.enabled.includes("music"),
    scripture: focus.enabled.includes("scripture"),
    books: focus.enabled.includes("books"),
  };
}

const KIND_TO_TYPE = { scripture: "scripture", song: "music", book: "books" } as const satisfies Record<
  Candidate["kind"],
  ContentType
>;

export function candidateType(candidate: Pick<Candidate, "kind">): ContentType {
  return KIND_TO_TYPE[candidate.kind];
}

export function filterCandidates(candidates: readonly Candidate[], filter: "all" | ContentType): Candidate[] {
  return filter === "all" ? [...candidates] : candidates.filter((c) => candidateType(c) === filter);
}

export const CANDIDATE_METHOD_LABELS: Record<CandidateMethod, string> = {
  recording: "Recording identified (online)",
  reference: "Spoken reference",
  exact: "Exact quote",
  partial: "Partial quote",
  approximate: "Approximate (paraphrase?)",
};

export const STATUS_LABELS: Record<CandidateStatus, string | null> = {
  pending: null,
  previewed: "Previewed",
  queued: "Queued",
  live: "Sent live",
};

/** "just now", "40 s ago", "3 min ago" relative to the session clock. */
export function describeAge(lastSeenMs: number, nowMs: number): string {
  const seconds = Math.max(0, Math.round((nowMs - lastSeenMs) / 1000));
  if (seconds < 10) return "just now";
  if (seconds < 60) return `${seconds} s ago`;
  return `${Math.floor(seconds / 60)} min ago`;
}

export function qualityTone(quality: MatchQuality): "discovery" | "accent" | "neutral" {
  return quality === "strong" ? "discovery" : quality === "good" ? "accent" : "neutral";
}

export function describeEngine(status: RecognitionStatus | null): { label: string; tone: "neutral" | "warning" | "discovery" } {
  switch (status?.engine) {
    case "ready":
      return { label: status.model ? `Ready · ${status.model}` : "Ready", tone: "discovery" };
    case "loading":
      return { label: "Loading speech model…", tone: "warning" };
    case "noModel":
      return { label: "No speech model", tone: "warning" };
    case "failed":
      return { label: "Speech model failed", tone: "warning" };
    default:
      return { label: "Recognition idle", tone: "neutral" };
  }
}

const SOUND_LABELS: Record<SoundLabel, string> = {
  silence: "Quiet",
  speech: "Speech",
  music: "Music",
  singing: "Singing or music",
  mixed: "Speech over music",
  uncertain: "Unclear",
};

/**
 * Plain-language sound label. The built-in classifier is an estimate and
 * says so; it only steers routing and is never shown to the audience.
 */
export function describeSound(sound: SoundView | null): { label: string; detail: string } | null {
  if (!sound) return null;
  return {
    label: SOUND_LABELS[sound.label],
    detail: sound.kind === "yamnet" ? "YAMNet" : "estimate",
  };
}
