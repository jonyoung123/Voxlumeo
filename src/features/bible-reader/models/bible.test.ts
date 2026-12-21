import { describe, expect, it } from "vitest";
import { chapterVerses, clampSelection, formatReference, MAX_SELECTED_VERSES, selectVerse, stepChapter, type BibleBook } from "./bible";

const books: BibleBook[] = [
  { code: "GEN", name: "Genesis", testament: "ot", chapters: 50 },
  { code: "EXO", name: "Exodus", testament: "ot", chapters: 40 },
  { code: "REV", name: "Revelation", testament: "nt", chapters: 22 },
];

describe("Bible navigation", () => {
  it("steps within a book and across book boundaries", () => {
    expect(stepChapter(books, { book: "GEN", chapter: 3 }, 1)).toEqual({ book: "GEN", chapter: 4 });
    expect(stepChapter(books, { book: "GEN", chapter: 50 }, 1)).toEqual({ book: "EXO", chapter: 1 });
    expect(stepChapter(books, { book: "EXO", chapter: 1 }, -1)).toEqual({ book: "GEN", chapter: 50 });
  });

  it("stops at either end of the canon and for unknown books", () => {
    expect(stepChapter(books, { book: "GEN", chapter: 1 }, -1)).toBeNull();
    expect(stepChapter(books, { book: "REV", chapter: 22 }, 1)).toBeNull();
    expect(stepChapter(books, { book: "XYZ", chapter: 1 }, 1)).toBeNull();
  });

  it("skips verse numbers an edition does not have", () => {
    expect(chapterVerses([["a", "", "c"]], 1)).toEqual([
      { number: 1, text: "a" },
      { number: 3, text: "c" },
    ]);
    expect(chapterVerses([["a"]], 2)).toEqual([]);
  });
});

describe("verse selection", () => {
  it("starts, extends in either direction and resets without shift", () => {
    const one = selectVerse(null, 5, false);
    expect(one).toEqual({ start: 5, end: 5 });
    expect(selectVerse(one, 8, true)).toEqual({ start: 5, end: 8 });
    expect(selectVerse(one, 2, true)).toEqual({ start: 2, end: 5 });
    expect(selectVerse({ start: 2, end: 5 }, 9, false)).toEqual({ start: 9, end: 9 });
  });

  it("caps a passage at the native limit", () => {
    expect(clampSelection({ start: 1, end: 100 })).toEqual({ start: 1, end: MAX_SELECTED_VERSES });
  });

  it("formats references with an en dash for ranges", () => {
    expect(formatReference("John", 3)).toBe("John 3");
    expect(formatReference("John", 3, { start: 16, end: 16 })).toBe("John 3:16");
    expect(formatReference("John", 3, { start: 16, end: 17 })).toBe("John 3:16–17");
  });
});
