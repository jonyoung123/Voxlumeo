import { afterEach, describe, expect, it, vi } from "vitest";
import { copyText } from "./clipboard";

describe("copyText", () => {
  afterEach(() => vi.restoreAllMocks());

  it("uses the Clipboard API when it works", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    vi.stubGlobal("navigator", { clipboard: { writeText } });
    expect(await copyText("192.168.0.154")).toBe(true);
    expect(writeText).toHaveBeenCalledWith("192.168.0.154");
    vi.unstubAllGlobals();
  });

  it("falls back to a selection copy when the WebView refuses the Clipboard API", async () => {
    vi.stubGlobal("navigator", { clipboard: { writeText: vi.fn().mockRejectedValue(new Error("NotAllowedError")) } });
    const exec = vi.fn().mockReturnValue(true);
    document.execCommand = exec;
    expect(await copyText("STUDIO-MAC.LOCAL (Voxlumeo Program)")).toBe(true);
    expect(exec).toHaveBeenCalledWith("copy");
    expect(document.querySelector("textarea")).toBeNull();
    vi.unstubAllGlobals();
  });

  it("reports failure when neither works", async () => {
    vi.stubGlobal("navigator", {});
    document.execCommand = vi.fn().mockReturnValue(false);
    expect(await copyText("x")).toBe(false);
    vi.unstubAllGlobals();
  });
});
