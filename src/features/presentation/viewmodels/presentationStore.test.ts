import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppError } from "@/core/errors/appError";
import type { PresentableContent, ProgramSnapshot } from "../models/program";
import { DEFAULT_OVERLAY_STYLE, DEFAULT_PROJECTOR_STYLE } from "../models/program";

const service = vi.hoisted(() => ({
  resolve: vi.fn(),
  snapshot: vi.fn(),
  takeLive: vi.fn(),
  navigate: vi.fn(),
  setLock: vi.fn(),
  blank: vi.fn(),
  restore: vi.fn(),
  clear: vi.fn(),
  setStyle: vi.fn(),
}));
vi.mock("../services/presentationService", () => ({ presentationService: service, PRESENTATION_EVENTS: {} }));

const store = await import("./presentationStore");
const { acceptPayload } = await import("./useAudienceRender");

const content: PresentableContent = {
  contentRef: { kind: "scripture", edition: "web", book: "JHN", chapter: 3, verseStart: 16, verseEnd: 17 },
  kind: "scripture",
  title: "John 3:16–17",
  subtitle: "WEB",
  blocks: [
    { label: "John 3:16", lines: ["For God so loved the world"], meta: "John 3:16 · WEB" },
    { label: "John 3:17", lines: ["For God didn't send his Son"], meta: "John 3:17 · WEB" },
  ],
};

function snapshot(patch: Partial<ProgramSnapshot> = {}): ProgramSnapshot {
  return {
    epoch: "e1",
    revision: 1,
    visible: false,
    locked: false,
    content: null,
    blockIndex: 0,
    overlayStyle: DEFAULT_OVERLAY_STYLE,
    projectorStyle: DEFAULT_PROJECTOR_STYLE,
    ...patch,
  };
}

beforeEach(() => {
  store.resetPresentationState();
  Object.values(service).forEach((fn) => fn.mockReset());
});

describe("program snapshots", () => {
  it("rejects stale revisions within a launch and accepts any revision after a restart", () => {
    store.applySnapshot(snapshot({ revision: 5 }));
    store.applySnapshot(snapshot({ revision: 3, visible: true }));
    expect(store.outputsStore.getState().program?.revision).toBe(5);
    store.applySnapshot(snapshot({ epoch: "e2", revision: 1 }));
    expect(store.outputsStore.getState().program).toMatchObject({ epoch: "e2", revision: 1 });
  });

  it("applies the same rule in the projector window", () => {
    const base = { epoch: "e1", revision: 4, visible: true, kind: null, lines: [], meta: null, style: DEFAULT_PROJECTOR_STYLE };
    expect(acceptPayload(null, base)).toBe(true);
    expect(acceptPayload(base, { ...base, revision: 4 })).toBe(false);
    expect(acceptPayload(base, { ...base, revision: 3 })).toBe(false);
    expect(acceptPayload(base, { ...base, revision: 5 })).toBe(true);
    expect(acceptPayload(base, { ...base, epoch: "e2", revision: 1 })).toBe(true);
  });
});

describe("preview and program separation", () => {
  it("keeps preview private: previewing never calls an output command", async () => {
    service.resolve.mockResolvedValue(content);
    await store.previewContent(content.contentRef, 1);
    expect(store.previewStore.getState()).toMatchObject({ content, blockIndex: 1 });
    expect(service.takeLive).not.toHaveBeenCalled();
    expect(store.outputsStore.getState().program).toBeNull();
  });

  it("clamps preview block navigation", async () => {
    service.resolve.mockResolvedValue(content);
    await store.previewContent(content.contentRef);
    store.stepPreview(-1);
    expect(store.previewStore.getState().blockIndex).toBe(0);
    store.stepPreview(1);
    store.stepPreview(1);
    expect(store.previewStore.getState().blockIndex).toBe(1);
  });

  it("takes the preview live only on the explicit action, with the revision it saw", async () => {
    store.applySnapshot(snapshot({ revision: 7 }));
    service.resolve.mockResolvedValue(content);
    await store.previewContent(content.contentRef, 1);
    service.takeLive.mockResolvedValue(snapshot({ revision: 8, visible: true, content, blockIndex: 1 }));
    expect(await store.takePreviewLive()).toBe(true);
    expect(service.takeLive).toHaveBeenCalledWith(content.contentRef, 1, 7);
    expect(store.outputsStore.getState().program).toMatchObject({ revision: 8, visible: true });
    expect(store.noticeStore.getState()?.message).toBe("Live: John 3:16–17");
  });

  it("refuses to take live with nothing in preview", async () => {
    expect(await store.takePreviewLive()).toBe(false);
    expect(service.takeLive).not.toHaveBeenCalled();
    expect(store.noticeStore.getState()?.tone).toBe("warning");
  });

  it("refetches the program after a stale revision and explains it", async () => {
    store.applySnapshot(snapshot({ revision: 2 }));
    service.takeLive.mockRejectedValue(new AppError({ code: "stale_revision", message: "x", retryable: true }));
    service.snapshot.mockResolvedValue(snapshot({ revision: 3, visible: true, content }));
    expect(await store.goLive(content.contentRef, "John 3:16")).toBe(false);
    expect(service.snapshot).toHaveBeenCalled();
    expect(store.outputsStore.getState().program?.revision).toBe(3);
    expect(store.noticeStore.getState()?.message).toMatch(/changed in the meantime/);
    expect(store.outputsStore.getState().busy).toBe(false);
  });

  it("explains a locked output", async () => {
    service.takeLive.mockRejectedValue(new AppError({ code: "program_locked", message: "x", retryable: false }));
    await store.goLive(content.contentRef, "John 3:16");
    expect(store.noticeStore.getState()?.message).toMatch(/locked/i);
  });

  it("blank toggles to restore without dropping content, and does nothing when empty", async () => {
    expect(await store.toggleBlank()).toBe(false);
    store.applySnapshot(snapshot({ visible: true, content }));
    service.blank.mockResolvedValue(snapshot({ revision: 2, visible: false, content }));
    await store.toggleBlank();
    expect(service.blank).toHaveBeenCalled();
    service.restore.mockResolvedValue(snapshot({ revision: 3, visible: true, content }));
    await store.toggleBlank();
    expect(service.restore).toHaveBeenCalled();
    expect(store.outputsStore.getState().program?.content).toEqual(content);
  });

  it("does not navigate when nothing is live", async () => {
    expect(await store.navigateProgram({ direction: "next" })).toBe(false);
    expect(service.navigate).not.toHaveBeenCalled();
  });
});

describe("queue", () => {
  it("is bounded, reorders and never goes live by itself", () => {
    for (let i = 0; i < store.QUEUE_LIMIT; i++) expect(store.queueContent(content.contentRef, `Item ${i}`)).toBe(true);
    expect(store.queueContent(content.contentRef, "One too many")).toBe(false);
    expect(store.queueStore.getState()).toHaveLength(store.QUEUE_LIMIT);
    expect(store.noticeStore.getState()?.message).toMatch(/queue is full/);

    const [first, second] = store.queueStore.getState();
    store.moveInQueue(second.id, -1);
    expect(store.queueStore.getState()[0].id).toBe(second.id);
    store.moveInQueue(second.id, -1);
    expect(store.queueStore.getState()[0].id).toBe(second.id);
    store.removeFromQueue(first.id);
    expect(store.queueStore.getState()).toHaveLength(store.QUEUE_LIMIT - 1);
    expect(service.takeLive).not.toHaveBeenCalled();
  });

  it("starts empty after a reset (nothing persisted)", () => {
    store.queueContent(content.contentRef, "x");
    store.resetPresentationState();
    expect(store.queueStore.getState()).toEqual([]);
    expect(store.previewStore.getState().content).toBeNull();
    expect(store.outputsStore.getState().program).toBeNull();
  });
});
