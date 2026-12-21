import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

const service = vi.hoisted(() => ({
  get: vi.fn(),
  setConsent: vi.fn(),
  searchLyrics: vi.fn(),
  lyrics: vi.fn(),
  importLyrics: vi.fn(),
  identify: vi.fn(),
}));
vi.mock("../services/providerService", () => ({ providerService: service }));
vi.mock("@/core/tauri/runtime", () => ({ getRuntimeKind: () => "desktop" }));
vi.mock("@/features/audio-listener/viewmodels/audioStore", () => ({ useAudio: () => ({ snapshot: { state: "idle" } }) }));
const previewContent = vi.hoisted(() => vi.fn());
vi.mock("@/features/presentation/viewmodels/presentationStore", () => ({ previewContent }));

const { OnlineLyricsPanel, IdentifyRecordingPanel } = await import("./OnlinePanels");
const { resetProviders } = await import("../viewmodels/useProviders");
const { requestLyricsLookup, lyricsLookupStore } = await import("../viewmodels/lyricsLookup");

const consentOff = { lyricsOnline: false, musicFingerprint: false, autoIdentify: false, onlineBible: false };
const off = { consent: consentOff, songrec: { installed: false, location: null } };
const on = { ...off, consent: { ...consentOff, lyricsOnline: true } };

const hymn = { id: 7, trackName: "Test Hymn", artistName: "Choir", albumName: null, durationSec: 125, instrumental: false, hasSynced: true, hasPlain: true };
const hymnLyrics = {
  id: 7,
  trackName: "Test Hymn",
  artistName: "Choir",
  albumName: null,
  durationSec: 125,
  kind: "synced",
  plain: null,
  lines: [{ timeMs: 1000, text: "First line" }],
  source: "LRCLIB",
};

beforeEach(() => {
  Object.values(service).forEach((f) => f.mockReset());
  previewContent.mockReset();
  resetProviders();
  lyricsLookupStore.setState({ track: "", artist: "", nonce: 0, auto: false });
});

describe("Online lyrics", () => {
  it("sends nothing until the operator opts in", async () => {
    service.get.mockResolvedValue(off);
    service.setConsent.mockResolvedValue(on);
    const user = userEvent.setup();
    render(<OnlineLyricsPanel onImported={() => {}} />);
    const toggle = await screen.findByRole("switch", { name: /Look up lyrics online/ });
    expect(screen.queryByRole("search")).not.toBeInTheDocument();
    expect(service.searchLyrics).not.toHaveBeenCalled();
    await user.click(toggle);
    expect(service.setConsent).toHaveBeenCalledWith({ ...consentOff, lyricsOnline: true });
    expect(await screen.findByRole("search", { name: "Online lyrics" })).toBeInTheDocument();
  });

  it("previews lyrics and imports only after rights are confirmed", async () => {
    service.get.mockResolvedValue(on);
    service.searchLyrics.mockResolvedValue([hymn]);
    service.lyrics.mockResolvedValue(hymnLyrics);
    service.importLyrics.mockResolvedValue({ id: "imp-1", title: "Test Hymn" });
    const onImported = vi.fn();
    const user = userEvent.setup();
    render(<OnlineLyricsPanel onImported={onImported} />);
    await user.type(await screen.findByRole("textbox", { name: "Song title" }), "Test Hymn");
    await user.click(screen.getByRole("button", { name: "Search" }));
    expect(service.searchLyrics).toHaveBeenCalledWith("Test Hymn", null);
    await user.click(await screen.findByRole("button", { name: "Show lyrics" }));
    expect(await screen.findByText("First line")).toBeInTheDocument();
    const add = screen.getByRole("button", { name: "Add to my library only" });
    expect(add).toBeDisabled();
    await user.click(screen.getByRole("checkbox", { name: /right to use and display/ }));
    await user.click(add);
    expect(service.importLyrics).toHaveBeenCalledWith(7, true);
    expect(onImported).toHaveBeenCalledWith({ id: "imp-1", title: "Test Hymn" });
    expect(previewContent).not.toHaveBeenCalled();
  });

  it("looks up an identified song's lyrics without retyping, and can add and preview it", async () => {
    service.get.mockResolvedValue(on);
    service.searchLyrics.mockResolvedValue([{ ...hymn, id: 3, trackName: "Other Song" }, hymn]);
    service.lyrics.mockResolvedValue(hymnLyrics);
    service.importLyrics.mockResolvedValue({ id: "imp-1", title: "Test Hymn" });
    requestLyricsLookup("Test Hymn (Live)", "Choir");
    const user = userEvent.setup();
    render(<OnlineLyricsPanel onImported={() => {}} />);
    // Searched and the matching result opened, with no typing.
    expect(await screen.findByText("First line")).toBeInTheDocument();
    expect(service.searchLyrics).toHaveBeenCalledWith("Test Hymn (Live)", "Choir");
    expect(service.lyrics).toHaveBeenCalledWith(7);
    expect(screen.getByRole("textbox", { name: "Song title" })).toHaveValue("Test Hymn (Live)");
    // Rights are still confirmed by the operator; preview stays private.
    const addAndPreview = screen.getByRole("button", { name: "Add and preview" });
    expect(addAndPreview).toBeDisabled();
    await user.click(screen.getByRole("checkbox", { name: /right to use and display/ }));
    await user.click(addAndPreview);
    expect(service.importLyrics).toHaveBeenCalledWith(7, true);
    expect(previewContent).toHaveBeenCalledWith({ kind: "song", songId: "imp-1" });
  });

  it("waits for consent before looking up an identified song", async () => {
    service.get.mockResolvedValue(off);
    service.setConsent.mockResolvedValue(on);
    service.searchLyrics.mockResolvedValue([]);
    requestLyricsLookup("Test Hymn", "Choir");
    const user = userEvent.setup();
    render(<OnlineLyricsPanel onImported={() => {}} />);
    expect(await screen.findByText("Find lyrics for “Test Hymn”")).toBeInTheDocument();
    expect(service.searchLyrics).not.toHaveBeenCalled();
    await user.click(screen.getByRole("switch", { name: /Look up lyrics online/ }));
    await vi.waitFor(() => expect(service.searchLyrics).toHaveBeenCalledWith("Test Hymn", "Choir"));
  });
});

describe("Identify a recording", () => {
  it("explains that SongRec is not installed and offers no identify action", async () => {
    service.get.mockResolvedValue(off);
    render(<IdentifyRecordingPanel onOpenSong={() => {}} />);
    expect(await screen.findByText("SongRec is not installed")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Identify/ })).not.toBeInTheDocument();
  });
});
