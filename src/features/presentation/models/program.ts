import { z } from "zod";

/**
 * Contracts mirrored from the native presentation module
 * (src-tauri/src/presentation). The native side owns the authoritative
 * ProgramState; the operator window holds a validated mirror fed by
 * snapshots and revisioned `presentation:program-updated` events.
 */

export const scriptureRefSchema = z.object({
  kind: z.literal("scripture"),
  edition: z.string(),
  book: z.string(),
  chapter: z.number().int(),
  verseStart: z.number().int(),
  verseEnd: z.number().int(),
});
export type ScriptureRef = z.infer<typeof scriptureRefSchema>;
const songRefSchema = z.object({
  kind: z.literal("song"),
  songId: z.string(),
  linesPerBlock: z.number().int().nullish(),
});
const bookRefSchema = z.object({
  kind: z.literal("book"),
  bookId: z.string(),
  chapter: z.number().int(),
  paragraphStart: z.number().int(),
  paragraphEnd: z.number().int(),
});
export const baseContentRefSchema = z.discriminatedUnion("kind", [scriptureRefSchema, songRefSchema, bookRefSchema]);
export type BaseContentRef = z.infer<typeof baseContentRefSchema>;

/**
 * Content with the operator's own wording (typed in the preview). The
 * native side resolves `base` and swaps in each block's lines; the block
 * count must match.
 */
const editedRefSchema = z.object({
  kind: z.literal("edited"),
  base: baseContentRefSchema,
  blocks: z.array(z.array(z.string())),
});
export const contentRefSchema = z.discriminatedUnion("kind", [scriptureRefSchema, songRefSchema, bookRefSchema, editedRefSchema]);
export type ContentRef = z.infer<typeof contentRefSchema>;

/** The reference underneath any edits. */
export function baseRef(ref: ContentRef): BaseContentRef {
  return ref.kind === "edited" ? ref.base : ref;
}

/** Most lines and characters per edited block (mirrors the native limits). */
export const MAX_EDITED_LINES = 8;
export const MAX_EDITED_LINE_CHARS = 400;

export const contentKindSchema = z.enum(["scripture", "song", "book"]);
export type ContentKind = z.infer<typeof contentKindSchema>;

export const contentBlockSchema = z.object({
  label: z.string(),
  lines: z.array(z.string()),
  meta: z.string(),
  /** Songs from timed (LRC) lyrics only: block start in the recording. */
  startMs: z.number().nonnegative().optional(),
});
export type ContentBlock = z.infer<typeof contentBlockSchema>;

export const presentableContentSchema = z.object({
  contentRef: contentRefSchema,
  kind: contentKindSchema,
  title: z.string(),
  subtitle: z.string(),
  blocks: z.array(contentBlockSchema).min(1),
  /** Rights line for licensed online text (operator-only). */
  notice: z.string().optional(),
});
export type PresentableContent = z.infer<typeof presentableContentSchema>;

export const STAGE_LAYOUTS = ["lowerThird", "center", "fullscreen"] as const;
export const TEXT_ALIGNS = ["left", "center", "right"] as const;
export const PLATES = ["none", "translucent", "solid"] as const;

export const outputStyleSchema = z.object({
  layout: z.enum(STAGE_LAYOUTS),
  align: z.enum(TEXT_ALIGNS),
  fontScale: z.number().min(0.5).max(2.5),
  plate: z.enum(PLATES),
  showMeta: z.boolean(),
  margin: z.number().int().min(0).max(20),
});
export type OutputStyle = z.infer<typeof outputStyleSchema>;
export type OutputTarget = "overlay" | "projector";

export const programSnapshotSchema = z.object({
  epoch: z.string(),
  revision: z.number().int().nonnegative(),
  visible: z.boolean(),
  locked: z.boolean(),
  content: presentableContentSchema.nullable(),
  blockIndex: z.number().int().nonnegative(),
  overlayStyle: outputStyleSchema,
  projectorStyle: outputStyleSchema,
});
export type ProgramSnapshot = z.infer<typeof programSnapshotSchema>;

/** Public render contract shared by the overlay and the projector. */
export const renderPayloadSchema = z.object({
  epoch: z.string(),
  revision: z.number().int().nonnegative(),
  visible: z.boolean(),
  kind: contentKindSchema.nullable(),
  lines: z.array(z.string()),
  meta: z.string().nullable(),
  style: outputStyleSchema,
});
export type RenderPayload = z.infer<typeof renderPayloadSchema>;

export const overlayStatusSchema = z.object({
  state: z.enum(["stopped", "running", "error"]),
  enabled: z.boolean(),
  url: z.string().nullable(),
  preferredPort: z.number().int(),
  port: z.number().int().nullable(),
  clients: z.number().int().nonnegative(),
  maxClients: z.number().int(),
  issue: z.object({ code: z.string(), message: z.string() }).nullable(),
});
export type OverlayStatus = z.infer<typeof overlayStatusSchema>;

export const audienceStatusSchema = z.object({ open: z.boolean(), fullscreen: z.boolean() });
export type AudienceStatus = z.infer<typeof audienceStatusSchema>;

export const monitorSchema = z.object({
  id: z.string(),
  name: z.string(),
  width: z.number().int(),
  height: z.number().int(),
  primary: z.boolean(),
});
export type MonitorInfo = z.infer<typeof monitorSchema>;

export type Navigation = { direction: "next" } | { direction: "previous" } | { direction: "to"; index: number };

export const DEFAULT_OVERLAY_STYLE: OutputStyle = Object.freeze({
  layout: "lowerThird",
  align: "center",
  fontScale: 1,
  plate: "none",
  showMeta: true,
  margin: 6,
}) as OutputStyle;

export const DEFAULT_PROJECTOR_STYLE: OutputStyle = Object.freeze({
  ...DEFAULT_OVERLAY_STYLE,
  layout: "fullscreen",
}) as OutputStyle;

/** Build the public payload for a monitor preview (same rule as native). */
export function renderFor(
  content: PresentableContent | null,
  blockIndex: number,
  visible: boolean,
  style: OutputStyle,
): Pick<RenderPayload, "visible" | "lines" | "meta" | "style" | "kind"> {
  const block = visible && content ? content.blocks[blockIndex] : undefined;
  return {
    visible: Boolean(block),
    kind: block && content ? content.kind : null,
    lines: block?.lines ?? [],
    meta: block && style.showMeta ? block.meta : null,
    style,
  };
}

/** Same block of the same reference (used to mark "this is live"). */
export function sameRef(a: ContentRef | null | undefined, b: ContentRef | null | undefined): boolean {
  return Boolean(a && b) && JSON.stringify(a) === JSON.stringify(b);
}

/* ---------- Operator summary used by the shell status bar ---------- */

export type ProgramVisibility = "blank" | "visible";
export type OverlayServiceStatus = "stopped" | "starting" | "running" | "error";
export type ProjectorStatus = "closed" | "open" | "disconnected";

export interface ProgramSummary {
  /** Monotonic revision; outputs reject anything older than what they hold. */
  revision: number;
  visibility: ProgramVisibility;
  locked: boolean;
  /** Short operator-facing label of what is on air, e.g. "John 3:16 (WEB)". */
  label: string | null;
  outputs: {
    overlay: OverlayServiceStatus;
    overlayClients: number;
    projector: ProjectorStatus;
  };
}

export const INITIAL_PROGRAM: ProgramSummary = Object.freeze({
  revision: 0,
  visibility: "blank",
  locked: false,
  label: null,
  outputs: { overlay: "stopped", overlayClients: 0, projector: "closed" },
}) as ProgramSummary;

export function summarize(
  program: ProgramSnapshot | null,
  overlay: OverlayStatus | null,
  projector: AudienceStatus | null,
): ProgramSummary {
  const block = program?.content?.blocks[program.blockIndex];
  return {
    revision: program?.revision ?? 0,
    visibility: program?.visible && block ? "visible" : "blank",
    locked: program?.locked ?? false,
    label: block ? block.label : null,
    outputs: {
      overlay: overlay?.state ?? "stopped",
      overlayClients: overlay?.state === "running" ? overlay.clients : 0,
      projector: projector?.open ? "open" : "closed",
    },
  };
}
