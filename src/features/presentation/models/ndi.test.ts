import { describe, expect, it } from "vitest";
import { isValidNdiSourceName, ndiStatusSchema } from "./ndi";

describe("NDI model", () => {
  it("accepts the same source names as the native side", () => {
    expect(isValidNdiSourceName("Voxlumeo Program")).toBe(true);
    expect(isValidNdiSourceName("Main-Hall_2.0")).toBe(true);
    expect(isValidNdiSourceName("  ")).toBe(false);
    expect(isValidNdiSourceName("Bad (name)")).toBe(false);
    expect(isValidNdiSourceName("x".repeat(49))).toBe(false);
    expect(isValidNdiSourceName("line\nbreak")).toBe(false);
  });

  it("parses the native status", () => {
    const parsed = ndiStatusSchema.parse({
      runtimeFound: false,
      runtimeVersion: null,
      runtimeMessage: "The NDI runtime is not installed.",
      downloadUrl: "http://ndi.link/NDIRedistV6Apple",
      running: false,
      config: { enabled: false, sourceName: "Voxlumeo Program", resolution: "hd1080" },
      receivers: 0,
      message: null,
    });
    expect(parsed.config.resolution).toBe("hd1080");
  });
});
