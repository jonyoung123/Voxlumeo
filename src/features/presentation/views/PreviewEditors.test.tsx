import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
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
const bible = vi.hoisted(() => ({ books: vi.fn(), book: vi.fn(), editions: vi.fn() }));
vi.mock("@/features/bible-reader/services/bibleData", () => ({ bibleData: bible }));

const store = await import("../viewmodels/presentationStore");
const { clampDraft } = await import("../viewmodels/useReferenceEditor");
const { PreviewMonitor, canStep, previewBoxesStore } = await import("./Monitors");

const john = (verseStart: number, verseEnd = verseStart) =>
  ({ kind: "scripture", edition: "web", book: "JHN", chapter: 3, verseStart, verseEnd }) as const;

function content(ref = john(1, 2)): PresentableContent {
  return {
    contentRef: ref,
    kind: "scripture",
    title: "John 3:1–2",
    subtitle: "WEB",
    blocks: [
      { label: "John 3:1", lines: ["Now there was a man"], meta: "John 3:1 · WEB" },
      { label: "John 3:2", lines: ["The same came to him"], meta: "John 3:2 · WEB" },
    ],
  };
}

function snapshot(patch: Partial<ProgramSnapshot> = {}): ProgramSnapshot {
  return {
    epoch: "e1",
    revision: 1,
    visible: true,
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
  previewBoxesStore.setState({ passage: true, wording: false });
  Object.values(service).forEach((fn) => fn.mockReset());
  bible.books.mockResolvedValue([
    { code: "JHN", name: "John", testament: "nt", chapters: 21 },
    { code: "ROM", name: "Romans", testament: "nt", chapters: 16 },
  ]);
  // John 3 has 36 verses.
  bible.book.mockResolvedValue([[], [], Array.from({ length: 36 }, (_, i) => `verse ${i + 1}`)]);
  store.outputsStore.setState((s) => ({ ...s, runtime: "desktop", program: snapshot() }));
});

describe("reference limits", () => {
  it("keeps chapters and verses inside the book, and passages to 40 verses", () => {
    expect(clampDraft({ book: "JHN", chapter: 30, verseStart: 0, verseEnd: 99 }, 21, 36)).toEqual({
      book: "JHN",
      chapter: 21,
      verseStart: 1,
      verseEnd: 36,
    });
    expect(clampDraft({ book: "PSA", chapter: 119, verseStart: 1, verseEnd: 176 }, 150, 176).verseEnd).toBe(40);
    expect(clampDraft({ book: "JHN", chapter: 3, verseStart: 20, verseEnd: 2 }, 21, 36).verseEnd).toBe(20);
  });

  it("lets Next and Previous continue through a Scripture chapter", () => {
    const one = { ...content(john(16)), blocks: [content().blocks[0]] };
    expect(canStep(one, 0, 1)).toBe(true);
    expect(canStep(one, 0, -1)).toBe(true);
    expect(canStep({ ...one, contentRef: john(1) }, 0, -1)).toBe(false);
    const song: PresentableContent = { ...one, kind: "song", contentRef: { kind: "song", songId: "x" } };
    expect(canStep(song, 0, 1)).toBe(false);
  });
});

describe("preview editors", () => {
  it("changes the chapter and verses of the Scripture in preview", async () => {
    store.previewStore.setState({ content: content(john(1, 3)), blockIndex: 0, loading: false });
    service.resolve.mockResolvedValue(content(john(16, 18)));
    const user = userEvent.setup();
    render(<PreviewMonitor showBlocks={false} />);
    const first = await screen.findByLabelText("First verse");
    expect(await screen.findByText("(of 36)")).toBeInTheDocument();
    await user.clear(first);
    await user.type(first, "16");
    await user.click(screen.getByRole("button", { name: "Show" }));
    // The span of three verses is kept: 16–18.
    expect(service.resolve).toHaveBeenCalledWith(john(16, 18));
    expect(service.takeLive).not.toHaveBeenCalled();
  });

  it("the Book list fills its own space and never covers the Chapter field", async () => {
    store.previewStore.setState({ content: content(john(1, 3)), blockIndex: 0, loading: false });
    render(<PreviewMonitor showBlocks={false} />);
    await screen.findByLabelText("First verse");
    const wrapper = screen.getByRole("combobox", { name: "Book" }).parentElement!;
    // The shared Select is 16rem on desktop; in the narrow preview column that overlapped Chapter.
    expect(wrapper.className).toContain("@lg:w-full");
    expect(wrapper.className).not.toContain("@lg:w-64");
  });

  it("edits the wording in preview without touching the program", async () => {
    store.previewStore.setState({ content: content(), blockIndex: 1, loading: false });
    service.resolve.mockImplementation(async (ref) => ({ ...content(), contentRef: ref }));
    const user = userEvent.setup();
    render(<PreviewMonitor showBlocks={false} />);
    await user.click(screen.getByRole("button", { name: "Edit wording" }));
    const box = screen.getByLabelText("John 3:2");
    await user.clear(box);
    await user.type(box, "The same came to Jesus by night{enter}and said");
    await user.click(screen.getByRole("button", { name: "Use this wording" }));
    expect(service.resolve).toHaveBeenCalledWith({
      kind: "edited",
      base: john(1, 2),
      blocks: [["Now there was a man"], ["The same came to Jesus by night", "and said"]],
    });
    expect(await screen.findByText(/Wording edited by you/)).toBeInTheDocument();
    expect(service.takeLive).not.toHaveBeenCalled();
  });

  it("collapses and expands the boxes, and keeps them that way for the next item", async () => {
    store.previewStore.setState({ content: content(), blockIndex: 0, loading: false });
    const user = userEvent.setup();
    const { unmount } = render(<PreviewMonitor showBlocks={false} />);
    const passage = screen.getByRole("button", { name: "Change passage" });
    const wording = screen.getByRole("button", { name: "Edit wording" });
    expect(passage).toHaveAttribute("aria-expanded", "true");
    expect(wording).toHaveAttribute("aria-expanded", "false");
    expect(screen.getByLabelText("First verse")).toBeInTheDocument();
    expect(screen.queryByLabelText("John 3:1")).not.toBeInTheDocument();
    // Closed, the passage box still names the passage.
    await user.click(passage);
    expect(passage).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByLabelText("First verse")).not.toBeInTheDocument();
    expect(screen.getAllByText("John 3:1–2").length).toBeGreaterThan(1);
    await user.click(wording);
    expect(screen.getByLabelText("John 3:1")).toBeInTheDocument();
    // A new item in preview keeps the operator's choice.
    unmount();
    store.previewStore.setState({ content: content(john(5, 6)), blockIndex: 0, loading: false });
    render(<PreviewMonitor showBlocks={false} />);
    expect(screen.getByRole("button", { name: "Change passage" })).toHaveAttribute("aria-expanded", "false");
    expect(screen.getByRole("button", { name: "Edit wording" })).toHaveAttribute("aria-expanded", "true");
  });

  it("will not apply an empty block", async () => {
    store.previewStore.setState({ content: content(), blockIndex: 0, loading: false });
    const user = userEvent.setup();
    render(<PreviewMonitor showBlocks={false} />);
    await user.click(screen.getByRole("button", { name: "Edit wording" }));
    await user.clear(screen.getByLabelText("John 3:1"));
    expect(screen.getByText("Every block needs at least one line.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Use this wording" })).toBeDisabled();
  });
});

describe("continuing through a chapter", () => {
  it("tells the operator when the chapter has ended", async () => {
    const live = snapshot({ revision: 4, content: content(john(36)) });
    store.applySnapshot(live);
    service.navigate.mockResolvedValue(live);
    await act(async () => {
      await store.navigateProgram({ direction: "next" });
    });
    expect(service.navigate).toHaveBeenCalledWith({ direction: "next" }, 4, false);
    expect(store.noticeStore.getState()?.message).toBe("That is the last verse of the chapter.");
  });
});
