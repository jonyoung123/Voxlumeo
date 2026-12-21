import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  candidateSchema,
  describeAge,
  filterCandidates,
  toNativeFocus,
  type Candidate,
} from "../models/recognition";

const service = vi.hoisted(() => ({
  snapshot: vi.fn(),
  setFocus: vi.fn(),
  setEdition: vi.fn(),
  setPaused: vi.fn(),
  rejectIdentifiedSong: vi.fn(),
  dismiss: vi.fn(),
  snooze: vi.fn(),
  mark: vi.fn(),
  models: vi.fn(),
  installModel: vi.fn(),
  cancelInstall: vi.fn(),
  removeModel: vi.fn(),
}));
const presentation = vi.hoisted(() => ({
  goLive: vi.fn(),
  previewContent: vi.fn(),
  queueContent: vi.fn(),
  notify: vi.fn(),
}));
vi.mock("../services/recognitionService", () => ({ recognitionService: service, RECOGNITION_EVENTS: {} }));
vi.mock("@/features/presentation/viewmodels/presentationStore", () => presentation);

const { recognitionStore, resetRecognitionState, suggestionActions, topSuggestion } = await import("./recognitionStore");
const { SuggestionCard } = await import("../views/SuggestionCard");

const john: Candidate = candidateSchema.parse({
  id: "c1",
  sessionId: "00112233aabbccdd",
  kind: "scripture",
  source: "localText",
  title: "John 3:16 (WEB)",
  subtitle: "Scripture",
  excerpt: "For God so loved the world, that he gave his one and only Son",
  highlights: [[0, 26]],
  heard: "for god so loved the world",
  method: "partial",
  quality: "strong",
  content: { kind: "scripture", edition: "web", book: "JHN", chapter: 3, verseStart: 16, verseEnd: 16 },
  firstSeenMs: 1000,
  lastSeenMs: 4000,
  hits: 2,
  status: "pending",
  alternatives: [
    {
      title: "John 3:15 (WEB)",
      excerpt: "that whoever believes in him should not perish",
      quality: "good",
      content: { kind: "scripture", edition: "web", book: "JHN", chapter: 3, verseStart: 15, verseEnd: 15 },
    },
  ],
});
const song: Candidate = { ...john, id: "c2", kind: "song", title: "Amazing Grace", content: { kind: "song", songId: "amazing-grace" } };

beforeEach(() => {
  resetRecognitionState();
  Object.values(service).forEach((fn) => fn.mockReset());
  Object.values(presentation).forEach((fn) => fn.mockReset());
  service.mark.mockResolvedValue({ sessionId: john.sessionId, candidates: [john] });
});

describe("recognition models", () => {
  it("maps focus, filters by type and describes age", () => {
    expect(toNativeFocus({ enabled: ["scripture"] })).toEqual({ music: false, scripture: true, books: false });
    expect(filterCandidates([john, song], "music").map((c) => c.id)).toEqual(["c2"]);
    expect(filterCandidates([john, song], "all")).toHaveLength(2);
    expect(describeAge(4000, 5000)).toBe("just now");
    expect(describeAge(0, 45_000)).toBe("45 s ago");
    expect(describeAge(0, 200_000)).toBe("3 min ago");
  });
});

describe("suggestion actions", () => {
  it("preview and queue never touch the program; only Go live does", async () => {
    presentation.previewContent.mockResolvedValue(true);
    presentation.queueContent.mockReturnValue(true);
    presentation.goLive.mockResolvedValue(true);
    await suggestionActions.preview(john);
    await suggestionActions.queue(john);
    expect(presentation.goLive).not.toHaveBeenCalled();
    expect(service.mark).toHaveBeenCalledWith("c1", "previewed");
    expect(service.mark).toHaveBeenCalledWith("c1", "queued");
    await suggestionActions.goLive(john, john.alternatives[0]);
    expect(presentation.goLive).toHaveBeenCalledWith(john.alternatives[0].content, "John 3:15 (WEB)");
    expect(service.mark).toHaveBeenCalledWith("c1", "live");
  });

  it("does not mark a suggestion when the output refused it", async () => {
    presentation.goLive.mockResolvedValue(false);
    await suggestionActions.goLive(john);
    expect(service.mark).not.toHaveBeenCalled();
  });

  it("picks the first pending suggestion as the top one", () => {
    recognitionStore.setState((s) => ({
      ...s,
      suggestions: { sessionId: "s", candidates: [{ ...john, status: "queued" }, song] },
    }));
    expect(topSuggestion()?.id).toBe("c2");
  });
});

describe("SuggestionCard", () => {
  it("shows evidence and alternatives without taking focus", async () => {
    const user = userEvent.setup();
    const before = document.activeElement;
    render(<SuggestionCard candidate={john} nowMs={5000} outputReady />);
    expect(document.activeElement).toBe(before);
    expect(screen.getByRole("heading", { name: "John 3:16 (WEB)" })).toBeInTheDocument();
    expect(screen.getByText("Strong match")).toBeInTheDocument();
    expect(screen.getByText("Partial quote")).toBeInTheDocument();
    expect(screen.getByText("Heard 2×")).toBeInTheDocument();
    expect(screen.getByText(/for god so loved the world/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "John 3:15 (WEB)" }));
    expect(screen.getByRole("heading", { name: "John 3:15 (WEB)" })).toBeInTheDocument();
    expect(screen.getByText("Alternative")).toBeInTheDocument();
  });

  it("disables Go live when no output exists", () => {
    render(<SuggestionCard candidate={john} nowMs={5000} outputReady={false} />);
    expect(screen.getByRole("button", { name: /Go live/ })).toBeDisabled();
    expect(screen.getByRole("button", { name: /Preview/ })).toBeEnabled();
  });
});

describe("wrong song", () => {
  beforeEach(() => vi.clearAllMocks());

  it("asks the native side to drop the identified recording and identify again", async () => {
    const status = { marker: "status after rejecting" };
    service.rejectIdentifiedSong.mockResolvedValue(status);
    await suggestionActions.rejectIdentifiedSong();
    expect(service.rejectIdentifiedSong).toHaveBeenCalledOnce();
    expect(recognitionStore.getState().status).toBe(status);
    expect(presentation.notify).toHaveBeenCalledWith(expect.stringContaining("identify it again"));
  });

  it("dismissing an identified recording's card says it will identify again", async () => {
    service.dismiss.mockResolvedValue({ sessionId: "00112233aabbccdd", candidates: [] });
    await suggestionActions.dismiss({ ...john, method: "recording", source: "fingerprint" });
    expect(presentation.notify).toHaveBeenCalledWith(expect.stringContaining("identify the song again"));
    vi.clearAllMocks();
    service.dismiss.mockResolvedValue({ sessionId: "00112233aabbccdd", candidates: [] });
    await suggestionActions.dismiss(john);
    expect(presentation.notify).not.toHaveBeenCalled();
  });
});
