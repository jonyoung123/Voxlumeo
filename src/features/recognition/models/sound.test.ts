import { describe, expect, it } from "vitest";
import { describeSound, modelInfoSchema, recognitionStatusSchema } from "./recognition";

const base = {
  engine: "ready",
  model: "Whisper base (English)",
  message: null,
  focus: { music: true, scripture: true, books: true },
  edition: "web",
  suggestionsPaused: false,
  backlog: 0,
  dropped: 0,
  lastLatencyMs: 70,
  realtimeFactor: 0.02,
};

describe("sound classification status", () => {
  it("parses the native Phase 7 fields, including the flattened auto-identify state", () => {
    const status = recognitionStatusSchema.parse({
      ...base,
      classifier: "yamnet",
      classifierMessage: null,
      sound: { label: "singing", confidence: 0.7, kind: "yamnet" },
      autoIdentify: {
        enabled: true,
        state: "resting",
        untilMs: 128_000,
        heard: { title: "Amazing Grace", artist: "Choir", librarySongId: "amazing-grace", atMs: 8_000 },
        message: null,
      },
    });
    expect(status.autoIdentify.state).toBe("resting");
    expect(status.autoIdentify.heard?.librarySongId).toBe("amazing-grace");
    expect(describeSound(status.sound)).toEqual({ label: "Singing or music", detail: "YAMNet" });
  });

  it("defaults safely when the fields are absent and labels the built-in classifier an estimate", () => {
    const status = recognitionStatusSchema.parse(base);
    expect(status.classifier).toBe("estimate");
    expect(status.sound).toBeNull();
    expect(status.autoIdentify.enabled).toBe(false);
    expect(describeSound(null)).toBeNull();
    expect(describeSound({ label: "mixed", confidence: 0.5, kind: "estimate" })).toEqual({
      label: "Speech over music",
      detail: "estimate",
    });
  });

  it("tells speech models from the optional sound classifier", () => {
    const yamnet = modelInfoSchema.parse({
      id: "yamnet",
      kind: "soundClassifier",
      name: "YAMNet sound classifier",
      description: "Optional.",
      sizeBytes: 16_093_355,
      source: "huggingface.co/audiomagic/yamnet-onnx",
      license: "Apache-2.0 (Google YAMNet)",
      recommended: false,
      state: "notInstalled",
      receivedBytes: 0,
      message: null,
    });
    expect(yamnet.kind).toBe("soundClassifier");
  });
});
