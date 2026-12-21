import { beforeEach, describe, expect, it, vi } from "vitest";
import { blockAt, isTimed, positionAt } from "../models/lyricTimeline";
import type { PresentableContent, ProgramSnapshot } from "../models/program";

const store = vi.hoisted(() => ({ navigateProgram: vi.fn(), notify: vi.fn() }));
vi.mock("./presentationStore", async () => {
  const { createStore } = await import("@/core/utils/createStore");
  return { ...store, outputsStore: createStore<{ program: ProgramSnapshot | null }>({ program: null }) };
});

const { followStore, followTick, startFollow, stopFollow } = await import("./lyricFollow");
const { outputsStore } = await import("./presentationStore");

const song: PresentableContent = {
  contentRef: { kind: "song", songId: "imp-1" },
  kind: "song",
  title: "Timed",
  subtitle: "",
  blocks: [
    { label: "1", lines: ["a"], meta: "", startMs: 1000 },
    { label: "2", lines: ["b"], meta: "", startMs: 4000 },
    { label: "3", lines: ["c"], meta: "", startMs: 9000 },
  ],
};

function program(blockIndex: number, content: PresentableContent | null = song): ProgramSnapshot {
  return {
    epoch: "e",
    revision: 1,
    visible: true,
    locked: false,
    content,
    blockIndex,
    overlayStyle: {} as ProgramSnapshot["overlayStyle"],
    projectorStyle: {} as ProgramSnapshot["projectorStyle"],
  };
}

beforeEach(() => {
  stopFollow();
  store.navigateProgram.mockReset().mockResolvedValue(true);
  store.notify.mockReset();
  (outputsStore as unknown as { setState: (v: unknown) => void }).setState({ program: program(0) });
  vi.spyOn(performance, "now").mockReturnValue(10_000);
});

describe("lyric timeline", () => {
  it("knows timed songs and finds the playing block", () => {
    expect(isTimed(song)).toBe(true);
    expect(isTimed({ ...song, blocks: [song.blocks[0], { ...song.blocks[1], startMs: undefined }] })).toBe(false);
    expect(isTimed({ ...song, kind: "scripture" })).toBe(false);
    expect(blockAt([1000, 4000, 9000], 0)).toBe(0);
    expect(blockAt([1000, 4000, 9000], 4000)).toBe(1);
    expect(blockAt([1000, 4000, 9000], 60_000)).toBe(2);
    expect(positionAt({ anchorClock: 100, anchorPosition: 1000, adjustMs: 250 }, 600)).toBe(1750);
  });
});

describe("follow timing", () => {
  it("advances with the timing from the operator's sync point", () => {
    expect(startFollow()).toBe(true);
    followTick(10_000 + 2_000); // position 3000 → still block 0
    expect(store.navigateProgram).not.toHaveBeenCalled();
    followTick(10_000 + 3_100); // position 4100 → block 1
    expect(store.navigateProgram).toHaveBeenCalledWith({ direction: "to", index: 1 }, true); // automatic: not the operator
  });

  it("stops the moment the operator moves a line by hand", async () => {
    startFollow();
    (outputsStore as unknown as { setState: (v: unknown) => void }).setState({ program: program(2) });
    followTick(10_100);
    expect(followStore.getState().anchor).toBeNull();
    expect(store.navigateProgram).not.toHaveBeenCalled();
  });

  it("stops when a different song goes on air and refuses untimed content", () => {
    startFollow();
    (outputsStore as unknown as { setState: (v: unknown) => void }).setState({
      program: program(0, { ...song, contentRef: { kind: "song", songId: "other" } }),
    });
    followTick(10_100);
    expect(followStore.getState().anchor).toBeNull();
    (outputsStore as unknown as { setState: (v: unknown) => void }).setState({
      program: program(0, { ...song, blocks: song.blocks.map((b) => ({ ...b, startMs: undefined })) }),
    });
    expect(startFollow()).toBe(false);
  });
});
