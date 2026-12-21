import { describe, expect, it } from "vitest";
import { BOOKMARK_LIMIT, bookmarkId, parseBookmarks, serializeBookmarks, type Bookmark } from "./bookmarks";

describe("bookmarks", () => {
  it("gives one stable id per target", () => {
    expect(bookmarkId({ kind: "scripture", book: "JHN", chapter: 3, verse: 16 })).toBe("scripture:JHN.3.16");
    expect(bookmarkId({ kind: "scripture", book: "JHN", chapter: 3, verse: null })).toBe("scripture:JHN.3.0");
    expect(bookmarkId({ kind: "song", songId: "amazing-grace" })).toBe("song:amazing-grace");
    expect(bookmarkId({ kind: "book", bookId: "orthodoxy", chapter: 2, paragraph: 5 })).toBe("book:orthodoxy.2.5");
  });

  it("round-trips references only: no timestamps or activity", () => {
    const items: Bookmark[] = [{ id: "song:a", label: "A", target: { kind: "song", songId: "a" } }];
    const raw = serializeBookmarks(items);
    expect(parseBookmarks(raw)).toEqual(items);
    expect(raw).not.toMatch(/time|date|opened|count/i);
  });

  it("drops corrupt, oversized or unknown data", () => {
    expect(parseBookmarks(null)).toEqual([]);
    expect(parseBookmarks("{nope")).toEqual([]);
    expect(parseBookmarks(JSON.stringify({ version: 2, items: [] }))).toEqual([]);
    expect(parseBookmarks("x".repeat(70 * 1024))).toEqual([]);
  });

  it("caps the number of bookmarks", () => {
    const many: Bookmark[] = Array.from({ length: BOOKMARK_LIMIT + 5 }, (_, i) => ({
      id: `song:s${i}`,
      label: `S${i}`,
      target: { kind: "song", songId: `s${i}` },
    }));
    expect(JSON.parse(serializeBookmarks(many)).items).toHaveLength(BOOKMARK_LIMIT);
  });
});
