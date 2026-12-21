import { z } from "zod";

/**
 * Match evidence shared by Scripture, song and book search. The native
 * matcher is the single owner of scoring; these are its labels. Raw scores
 * are never shown: qualitative bands are comparable within a type only.
 */
export const matchMethodSchema = z.enum(["exact", "partial", "approximate", "keyword"]);
export type MatchMethod = z.infer<typeof matchMethodSchema>;
export const matchQualitySchema = z.enum(["weak", "good", "strong"]);
export type MatchQuality = z.infer<typeof matchQualitySchema>;
/** [start, end) UTF-16 ranges into the excerpt. */
export const highlightsSchema = z.array(z.tuple([z.number().int(), z.number().int()]));

export const METHOD_LABELS: Record<MatchMethod, string> = {
  exact: "Exact quote",
  partial: "Partial quote",
  approximate: "Approximate",
  keyword: "Shares words",
};

export const QUALITY_LABELS: Record<MatchQuality, string> = {
  strong: "Strong match",
  good: "Good match",
  weak: "Weak match",
};

export const contentSourceSchema = z.enum(["bundled", "imported"]);
export type ContentSource = z.infer<typeof contentSourceSchema>;
