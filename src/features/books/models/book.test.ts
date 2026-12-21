import { describe, expect, it } from "vitest";
import { bookDocSchema, chapterViewFromDoc, formatPassage, MAX_PASSAGE_PARAGRAPHS, selectParagraph } from "./book";

describe("book passages", () => {
  it("selects and extends paragraphs up to the native limit", () => {
    const first = selectParagraph(null, 4, true);
    expect(first).toEqual({ start: 4, end: 4 });
    expect(selectParagraph(first, 6, true)).toEqual({ start: 4, end: 6 });
    expect(selectParagraph(first, 40, true)).toEqual({ start: 4, end: 4 + MAX_PASSAGE_PARAGRAPHS - 1 });
  });

  it("labels passages with one-based paragraph numbers, never page numbers", () => {
    expect(formatPassage("Chapter II", { start: 0, end: 0 })).toBe("Chapter II, ¶ 1");
    expect(formatPassage("Chapter II", { start: 2, end: 4 })).toBe("Chapter II, ¶ 3–5");
  });

  it("builds a chapter view from a bundled book file", () => {
    const doc = bookDocSchema.parse({
      id: "orthodoxy",
      title: "Orthodoxy",
      author: "G. K. Chesterton",
      rights: "Public domain",
      chapterCount: 2,
      paragraphCount: 3,
      chapters: [
        { title: "Preface", paragraphs: ["a"] },
        { title: "The Maniac", paragraphs: ["b", "c"] },
      ],
    });
    const view = chapterViewFromDoc(doc, 1);
    expect(view).toMatchObject({ chapter: 1, title: "The Maniac", paragraphs: ["b", "c"], chapterTitles: ["Preface", "The Maniac"] });
    expect(view?.book.source).toBe("bundled");
    expect(view?.book).not.toHaveProperty("chapters");
    expect(chapterViewFromDoc(doc, 5)).toBeNull();
  });
});
