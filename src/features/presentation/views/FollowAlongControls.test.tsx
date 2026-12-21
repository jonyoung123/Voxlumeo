import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { followView, type FollowStatus } from "../models/follow";
import { DEFAULT_OVERLAY_STYLE, DEFAULT_PROJECTOR_STYLE, type PresentableContent, type ProgramSnapshot } from "../models/program";

const service = vi.hoisted(() => ({ setFollowMode: vi.fn(), followStatus: vi.fn() }));
vi.mock("../services/presentationService", () => ({ presentationService: service, PRESENTATION_EVENTS: {} }));

const { audioStore } = await import("@/features/audio-listener/viewmodels/audioStore");
const { outputsStore } = await import("../viewmodels/presentationStore");
const { applyFollowStatus, followAlongStore, onFollowMoved } = await import("../viewmodels/followAlong");
const { followStore: timingStore, followTick } = await import("../viewmodels/lyricFollow");
const { FollowAlongControls } = await import("./FollowAlongControls");

const song: PresentableContent = {
  contentRef: { kind: "song", songId: "amazing-grace", linesPerBlock: null },
  kind: "song",
  title: "Amazing Grace",
  subtitle: "",
  blocks: [
    { label: "Verse 1", lines: ["Amazing grace how sweet the sound"], meta: "" },
    { label: "Verse 1", lines: ["That saved a wretch like me"], meta: "" },
  ],
};

function program(over: Partial<ProgramSnapshot> = {}): ProgramSnapshot {
  return {
    epoch: "e",
    revision: 3,
    visible: true,
    locked: false,
    content: song,
    blockIndex: 0,
    overlayStyle: DEFAULT_OVERLAY_STYLE,
    projectorStyle: DEFAULT_PROJECTOR_STYLE,
    ...over,
  };
}

const on: FollowStatus = { enabled: true, resumesInMs: null };

describe("followView", () => {
  it("explains every state in plain words", () => {
    expect(followView(null, program(), true, null)).toEqual({ state: "off" });
    expect(followView({ enabled: false, resumesInMs: null }, program(), true, null)).toEqual({ state: "off" });
    expect(followView(on, program(), true, null)).toEqual({ state: "following" });
    expect(followView(on, program(), true, 4_100)).toEqual({ state: "yourTurn", seconds: 5 });
    expect(followView(on, program({ visible: false }), true, null)).toMatchObject({ reason: expect.stringContaining("blank") });
    expect(followView(on, program({ locked: true }), true, null)).toMatchObject({ reason: expect.stringContaining("locked") });
    expect(followView(on, program(), false, null)).toMatchObject({ reason: expect.stringContaining("Start listening") });
    expect(followView(on, program({ content: null }), true, null)).toMatchObject({ state: "paused" });
    expect(followView(on, program({ content: { ...song, kind: "book" } }), true, null)).toMatchObject({
      reason: expect.stringContaining("by hand"),
    });
  });
});

describe("Follow along control", () => {
  beforeEach(() => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    outputsStore.setState((s) => ({ ...s, runtime: "desktop", program: program() }));
    audioStore.setState((s) => ({ ...s, snapshot: { ...s.snapshot, state: "listening" } }));
    followAlongStore.setState({ status: { enabled: false, resumesInMs: null }, resumesInMs: null });
    service.setFollowMode.mockImplementation(async (enabled: boolean) => ({ enabled, resumesInMs: null }));
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("is off until the operator turns it on, then follows", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    render(<FollowAlongControls content={song} disabled={false} />);
    const toggle = screen.getByRole("switch", { name: "Follow along" });
    expect(toggle).not.toBeChecked();
    await user.click(toggle);
    expect(service.setFollowMode).toHaveBeenCalledWith(true);
    expect(await screen.findByText("Following")).toBeInTheDocument();
  });

  it("shows that the operator has control, counts down, then follows again", async () => {
    render(<FollowAlongControls content={song} disabled={false} />);
    act(() => applyFollowStatus({ enabled: true, resumesInMs: 5_000 }));
    expect(screen.getByText("You have control")).toBeInTheDocument();
    expect(screen.getByText(/Following again in 5 s/)).toBeInTheDocument();
    act(() => vi.advanceTimersByTime(2_250));
    expect(screen.getByText(/Following again in 3 s/)).toBeInTheDocument();
    act(() => vi.advanceTimersByTime(3_000));
    expect(screen.getByText("Following")).toBeInTheDocument();
  });

  it("finding the line in a timed song starts Follow timing from there", () => {
    const timed: PresentableContent = {
      ...song,
      blocks: song.blocks.map((b, i) => ({ ...b, startMs: 10_000 + i * 8_000 })),
    };
    outputsStore.setState((s) => ({ ...s, program: program({ content: timed, revision: 3 }) }));
    timingStore.setState({ anchor: null, key: null, expected: null, moving: false, waitFor: null });
    followAlongStore.setState({ status: on, resumesInMs: null });

    // Follow along moved to block 2 (revision 4); the recording is at 18.4 s.
    onFollowMoved({ revision: 4, blockIndex: 1, positionMs: 18_400 });
    const started = timingStore.getState();
    expect(started.anchor?.anchorPosition).toBe(18_400);
    expect(started.expected).toBe(1);

    // The program update has not arrived yet: that is not a manual move.
    followTick(performance.now());
    expect(timingStore.getState().anchor).not.toBeNull();
    outputsStore.setState((s) => ({ ...s, program: program({ content: timed, revision: 4, blockIndex: 1 }) }));
    followTick(performance.now());
    expect(timingStore.getState().anchor).not.toBeNull();

    // Found again later: re-aligned, keeping the operator's nudge.
    timingStore.setState((s) => ({ ...s, anchor: s.anchor && { ...s.anchor, adjustMs: 250 } }));
    onFollowMoved({ revision: 6, blockIndex: 1, positionMs: 21_000 });
    expect(timingStore.getState().anchor).toMatchObject({ anchorPosition: 21_000, adjustMs: 250 });
  });

  it("untimed songs, and Follow along being off, never start timing", () => {
    timingStore.setState({ anchor: null, key: null, expected: null, moving: false, waitFor: null });
    followAlongStore.setState({ status: on, resumesInMs: null });
    onFollowMoved({ revision: 4, blockIndex: 1, positionMs: 12_000 });
    expect(timingStore.getState().anchor).toBeNull();
    followAlongStore.setState({ status: { enabled: false, resumesInMs: null }, resumesInMs: null });
    onFollowMoved({ revision: 4, blockIndex: 1, positionMs: 12_000 });
    expect(timingStore.getState().anchor).toBeNull();
  });

  it("is not offered for book passages", () => {
    const { container } = render(<FollowAlongControls content={{ ...song, kind: "book" }} disabled={false} />);
    expect(container).toBeEmptyDOMElement();
  });
});
