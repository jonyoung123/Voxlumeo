import { describe, expect, it } from "vitest";
import { readingSchema } from "@/features/settings/models/preferences";
import { isOnlineEdition, localEditionFor, onlineChapterSchema, toEdition } from "./onlineBible";

describe("online Bible versions", () => {
  it("keeps search and recognition on a bundled edition", () => {
    expect(isOnlineEdition("ab-78a9f6124f344018-01")).toBe(true);
    expect(isOnlineEdition("web")).toBe(false);
    expect(localEditionFor("ab-78a9f6124f344018-01")).toBe("web");
    expect(localEditionFor("kjv")).toBe("kjv");
  });

  it("shapes a version for the reader's edition picker", () => {
    const edition = toEdition({ editionId: "ab-1", abbreviation: "NLT", name: "New Living Translation", description: "", language: "English" });
    expect(edition).toMatchObject({ id: "ab-1", abbreviation: "NLT", online: true });
    expect(edition.rightsNotice).toMatch(/publisher/);
  });

  it("accepts online edition ids as the reading edition", () => {
    const base = { size: "m", width: "normal", spacing: "normal" };
    expect(readingSchema.parse({ ...base, edition: "ab-78a9f6124f344018-01" }).edition).toBe("ab-78a9f6124f344018-01");
    expect(readingSchema.parse({ ...base, edition: "AB/../x" }).edition).toBe("web");
  });

  it("validates chapters from the native side", () => {
    const parsed = onlineChapterSchema.parse({
      editionId: "ab-1",
      book: "JHN",
      chapter: 3,
      verses: [{ number: 16, text: "For God so loved the world" }],
      copyright: "© Publisher",
    });
    expect(parsed.verses[0].number).toBe(16);
  });
});
