"use client";

import { useEffect, useMemo } from "react";
import { z } from "zod";
import { AppError } from "@/core/errors/appError";
import { listenEvent } from "@/core/tauri/events";
import { getRuntimeKind } from "@/core/tauri/runtime";
import { createStore, useStore } from "@/core/utils/createStore";
import {
  audienceStatusSchema,
  overlayStatusSchema,
  programSnapshotSchema,
  summarize,
  type AudienceStatus,
  type ContentRef,
  type Navigation,
  type OutputStyle,
  type OutputTarget,
  type OverlayStatus,
  type PresentableContent,
  type ProgramSnapshot,
  type ProgramSummary,
} from "../models/program";
import { PRESENTATION_EVENTS, presentationService as service } from "../services/presentationService";

/* ------------------------------------------------------------------ *
 * Stores. Module-level so they survive route changes. None of this is
 * persisted: on restart the queue and preview are empty and the program
 * is blank (AGENTS.md §6).
 * ------------------------------------------------------------------ */

export type Runtime = "unknown" | "browser" | "desktop";

export interface OutputsState {
  runtime: Runtime;
  /** Mirror of the native program; null until the first snapshot. */
  program: ProgramSnapshot | null;
  overlay: OverlayStatus | null;
  projector: AudienceStatus;
  /** An output-changing request is in flight. */
  busy: boolean;
}

export const outputsStore = createStore<OutputsState>({
  runtime: "unknown",
  program: null,
  overlay: null,
  projector: { open: false, fullscreen: false },
  busy: false,
});

export interface PreviewState {
  content: PresentableContent | null;
  blockIndex: number;
  loading: boolean;
}

/** Private preview: never sent to any output. */
export const previewStore = createStore<PreviewState>({ content: null, blockIndex: 0, loading: false });

export interface QueueItem {
  id: string;
  ref: ContentRef;
  title: string;
  subtitle: string;
}

export const QUEUE_LIMIT = 30;
export const queueStore = createStore<readonly QueueItem[]>([]);

export interface OperatorNotice {
  id: number;
  tone: "info" | "warning";
  message: string;
}

export const noticeStore = createStore<OperatorNotice | null>(null);

let noticeId = 0;
export function notify(message: string, tone: OperatorNotice["tone"] = "info"): void {
  noticeId += 1;
  noticeStore.setState({ id: noticeId, tone, message });
}

export function dismissNotice(): void {
  noticeStore.setState(null);
}

/* ------------------------------ Hooks ------------------------------ */

const SERVER_OUTPUTS = outputsStore.getState();

export function useOutputs(): OutputsState {
  return useStore(outputsStore, () => SERVER_OUTPUTS);
}

export function usePreview(): PreviewState {
  return useStore(previewStore);
}

export function useQueue(): readonly QueueItem[] {
  return useStore(queueStore);
}

export function useOperatorNotice(): OperatorNotice | null {
  return useStore(noticeStore);
}

/** Compact program/output summary for the shell status bar. */
export function useProgramSummary(): ProgramSummary {
  const { program, overlay, projector } = useOutputs();
  return useMemo(() => summarize(program, overlay, projector), [program, overlay, projector]);
}

/* ----------------------------- Sync ------------------------------- */

export function applySnapshot(next: ProgramSnapshot): void {
  outputsStore.setState((prev) => {
    const current = prev.program;
    // Reject stale revisions; a new epoch means the app restarted.
    if (current && current.epoch === next.epoch && next.revision < current.revision) return prev;
    return { ...prev, program: next };
  });
}

/**
 * Mount once in the operator root. Loads snapshots and subscribes to
 * native events at a stable lifecycle boundary; unsubscribes on unmount.
 */
export function usePresentationSync(): void {
  useEffect(() => {
    const runtime = getRuntimeKind();
    outputsStore.setState((s) => ({ ...s, runtime }));
    if (runtime !== "desktop") return;

    let cancelled = false;
    void Promise.allSettled([service.snapshot(), service.overlayStatus(), service.audienceStatus()]).then(
      ([program, overlay, projector]) => {
        if (cancelled) return;
        if (program.status === "fulfilled") applySnapshot(program.value);
        outputsStore.setState((s) => ({
          ...s,
          overlay: overlay.status === "fulfilled" ? overlay.value : s.overlay,
          projector: projector.status === "fulfilled" ? projector.value : s.projector,
        }));
      },
    );
    const unlisteners = [
      listenEvent(PRESENTATION_EVENTS.programUpdated, programSnapshotSchema, applySnapshot),
      listenEvent(PRESENTATION_EVENTS.broadcastStatus, overlayStatusSchema, (overlay) =>
        outputsStore.setState((s) => ({ ...s, overlay })),
      ),
      listenEvent(PRESENTATION_EVENTS.broadcastClients, z.number().int().nonnegative(), (clients) =>
        outputsStore.setState((s) => (s.overlay ? { ...s, overlay: { ...s.overlay, clients } } : s)),
      ),
      listenEvent(PRESENTATION_EVENTS.displayStatus, audienceStatusSchema, (projector) =>
        outputsStore.setState((s) => ({ ...s, projector })),
      ),
    ];
    return () => {
      cancelled = true;
      unlisteners.forEach((stop) => stop());
    };
  }, []);
}

/* ---------------------------- Actions ----------------------------- */

const MESSAGES: Record<string, string> = {
  stale_revision: "The output changed in the meantime. Check what is live, then try again.",
  program_locked: "Output is locked. Unlock it before replacing what is live.",
  native_unavailable: "Presenting needs the Voxlumeo desktop app. The browser preview cannot drive outputs.",
};

function describe(error: unknown): string {
  const appError = AppError.from(error);
  return MESSAGES[appError.code] ?? appError.message;
}

async function programAction(run: (revision: number) => Promise<ProgramSnapshot>, done?: string): Promise<boolean> {
  const revision = outputsStore.getState().program?.revision ?? 0;
  outputsStore.setState((s) => ({ ...s, busy: true }));
  try {
    applySnapshot(await run(revision));
    if (done) notify(done);
    return true;
  } catch (error) {
    const appError = AppError.from(error);
    if (appError.code === "stale_revision") {
      await service.snapshot().then(applySnapshot, () => undefined);
    }
    notify(describe(error), "warning");
    return false;
  } finally {
    outputsStore.setState((s) => ({ ...s, busy: false }));
  }
}

/** Resolve content into the private preview (never reaches an output). */
export async function previewContent(ref: ContentRef, blockIndex = 0): Promise<boolean> {
  previewStore.setState((s) => ({ ...s, loading: true }));
  try {
    const content = await service.resolve(ref);
    previewStore.setState({
      content,
      blockIndex: Math.min(Math.max(blockIndex, 0), content.blocks.length - 1),
      loading: false,
    });
    return true;
  } catch (error) {
    previewStore.setState((s) => ({ ...s, loading: false }));
    notify(describe(error), "warning");
    return false;
  }
}

export function selectPreviewBlock(index: number): void {
  previewStore.setState((s) =>
    s.content ? { ...s, blockIndex: Math.min(Math.max(index, 0), s.content.blocks.length - 1) } : s,
  );
}

export function stepPreview(delta: 1 | -1): void {
  selectPreviewBlock(previewStore.getState().blockIndex + delta);
}

export function clearPreview(): void {
  previewStore.setState({ content: null, blockIndex: 0, loading: false });
}

/** The explicit operator action that sends the preview to every output. */
export function takePreviewLive(): Promise<boolean> {
  const { content, blockIndex } = previewStore.getState();
  if (!content) {
    notify("Nothing is in preview. Choose something to prepare first.", "warning");
    return Promise.resolve(false);
  }
  return programAction((rev) => service.takeLive(content.contentRef, blockIndex, rev), `Live: ${content.title}`);
}

/** "Go live" from a reader: still an explicit, labelled operator action. */
export function goLive(ref: ContentRef, title: string, blockIndex = 0): Promise<boolean> {
  return programAction((rev) => service.takeLive(ref, blockIndex, rev), `Live: ${title}`);
}

/**
 * Next/Previous on the live item. For Scripture they continue verse by
 * verse through the chapter (natively); at its first or last verse nothing
 * changes and the operator is told.
 */
export async function navigateProgram(navigation: Navigation, automatic = false): Promise<boolean> {
  const before = outputsStore.getState().program;
  if (!before?.content) return false;
  const ok = await programAction((rev) => service.navigate(navigation, rev, automatic));
  const after = outputsStore.getState().program;
  if (ok && navigation.direction !== "to" && after && after.revision === before.revision) {
    const scripture = baseRefKind(before.content.contentRef) === "scripture";
    notify(
      navigation.direction === "next"
        ? scripture
          ? "That is the last verse of the chapter."
          : "That is the last part."
        : scripture
          ? "That is the first verse of the chapter."
          : "That is the first part.",
    );
  }
  return ok;
}

function baseRefKind(ref: ContentRef): string {
  return ref.kind === "edited" ? ref.base.kind : ref.kind;
}

export function toggleBlank(): Promise<boolean> {
  const program = outputsStore.getState().program;
  if (program?.visible) return programAction(() => service.blank());
  if (program?.content) return programAction(() => service.restore());
  return Promise.resolve(false);
}

export function toggleLock(): Promise<boolean> {
  const locked = outputsStore.getState().program?.locked ?? false;
  return programAction(() => service.setLock(!locked), locked ? "Output unlocked" : "Output locked");
}

export function clearProgram(): Promise<boolean> {
  return programAction((rev) => service.clear(rev), "Output cleared");
}

export function applyStyle(target: OutputTarget, style: OutputStyle): Promise<boolean> {
  return programAction(
    (rev) => service.setStyle(target, style, rev),
    target === "overlay" ? "Overlay style applied" : "Projector style applied",
  );
}

/* Queue: approved for later, still needs an explicit take. */

let queueId = 0;
export function queueContent(ref: ContentRef, title: string, subtitle = ""): boolean {
  const queue = queueStore.getState();
  if (queue.length >= QUEUE_LIMIT) {
    notify(`The queue is full (${QUEUE_LIMIT} items). Remove something first.`, "warning");
    return false;
  }
  queueId += 1;
  queueStore.setState([...queue, { id: `q${queueId}`, ref, title, subtitle }]);
  notify(`Queued: ${title}`);
  return true;
}

export function removeFromQueue(id: string): void {
  queueStore.setState((q) => q.filter((item) => item.id !== id));
}

export function moveInQueue(id: string, delta: 1 | -1): void {
  queueStore.setState((q) => {
    const index = q.findIndex((item) => item.id === id);
    const target = index + delta;
    if (index < 0 || target < 0 || target >= q.length) return q;
    const next = [...q];
    [next[index], next[target]] = [next[target], next[index]];
    return next;
  });
}

export function clearQueue(): void {
  queueStore.setState([]);
}

/* Outputs */

async function outputAction<T>(run: () => Promise<T>, apply: (value: T) => void): Promise<boolean> {
  try {
    apply(await run());
    return true;
  } catch (error) {
    notify(describe(error), "warning");
    return false;
  }
}

const setOverlay = (overlay: OverlayStatus) => outputsStore.setState((s) => ({ ...s, overlay }));
const setProjector = (projector: AudienceStatus) => outputsStore.setState((s) => ({ ...s, projector }));

export const overlayActions = {
  start: (anyPort = false) => outputAction(() => service.startOverlay(anyPort), setOverlay),
  stop: () => outputAction(() => service.stopOverlay(), setOverlay),
  rotateToken: () => outputAction(() => service.rotateOverlayToken(), setOverlay),
  setPort: (port: number) => outputAction(() => service.setOverlayPort(port), setOverlay),
};

export const projectorActions = {
  open: (monitorId: string | null, fullscreen: boolean) =>
    outputAction(() => service.openAudience(monitorId, fullscreen), setProjector),
  close: () => outputAction(() => service.closeAudience(), setProjector),
};

/** Test helper: reset all operator presentation state. */
export function resetPresentationState(): void {
  outputsStore.setState({
    runtime: "unknown",
    program: null,
    overlay: null,
    projector: { open: false, fullscreen: false },
    busy: false,
  });
  clearPreview();
  clearQueue();
  noticeStore.setState(null);
}
