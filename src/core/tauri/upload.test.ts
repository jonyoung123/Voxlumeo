import { describe, expect, it } from "vitest";
import { uploadHeaders } from "./upload";

describe("upload headers", () => {
  it("always states the rights confirmation and omits empty hints", () => {
    expect(uploadHeaders({ fileName: "a.txt", bytes: new Uint8Array(), title: "  ", rightsConfirmed: false })).toEqual({
      "x-voxlumeo-file-name": "a.txt",
      "x-voxlumeo-rights-confirmed": "false",
    });
    expect(
      uploadHeaders({ fileName: "b.epub", bytes: new Uint8Array(), title: " Orthodoxy ", author: "Chesterton", rightsConfirmed: true }),
    ).toMatchObject({ "x-voxlumeo-title": "Orthodoxy", "x-voxlumeo-author": "Chesterton", "x-voxlumeo-rights-confirmed": "true" });
  });
});
