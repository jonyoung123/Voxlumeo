import { describe, expect, it } from "vitest";
import { arrangement, filterSongs, songSchema, summarizeSong } from "./song";

const song = songSchema.parse({
  id: "it-is-well",
  title: "It Is Well",
  authors: ["Horatio Spafford"],
  rights: "Public domain",
  sections: [
    { id: "v1", label: "Verse 1", kind: "verse", lines: ["When peace like a river"] },
    { id: "c", label: "Chorus", kind: "chorus", lines: ["It is well"] },
    { id: "v2", label: "Verse 2", kind: "verse", lines: ["Though Satan should buffet"] },
  ],
  order: ["v1", "c", "v2", "c", "missing"],
});

describe("song arrangement", () => {
  it("follows the sung order with repeats and skips unknown sections", () => {
    expect(arrangement(song).map((s) => s.id)).toEqual(["v1", "c", "v2", "c"]);
  });

  it("falls back to the written order", () => {
    expect(arrangement({ ...song, order: [] }).map((s) => s.id)).toEqual(["v1", "c", "v2"]);
    expect(arrangement({ ...song, order: ["nope"] }).map((s) => s.id)).toEqual(["v1", "c", "v2"]);
  });

  it("parses bundled songs without a source as bundled and tolerates unknown kinds", () => {
    const parsed = songSchema.parse({ ...song, source: undefined, sections: [{ id: "x", label: "Tag", kind: "tag", lines: [] }] });
    expect(parsed.source).toBe("bundled");
    expect(parsed.sections[0].kind).toBe("other");
    expect(summarizeSong(song)).toMatchObject({ sectionCount: 3, hasTiming: false });
  });

  it("filters by title or author only", () => {
    const list = [summarizeSong(song), { ...summarizeSong(song), id: "x", title: "Rock of Ages", authors: ["Toplady"] }];
    expect(filterSongs(list, "rock").map((s) => s.id)).toEqual(["x"]);
    expect(filterSongs(list, "SPAFFORD").map((s) => s.id)).toEqual(["it-is-well"]);
    expect(filterSongs(list, "river")).toEqual([]);
    expect(filterSongs(list, "  ")).toHaveLength(2);
  });
});
