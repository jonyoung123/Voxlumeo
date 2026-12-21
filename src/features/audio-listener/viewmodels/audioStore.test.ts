import { beforeEach, describe, expect, it, vi } from "vitest";
import { INITIAL_AUDIO_SNAPSHOT, describeLevel, formatElapsed, hasSession, type AudioSnapshot, type LevelUpdate } from "../models/audioSession";

const service = vi.hoisted(() => ({
  devices: vi.fn(),
  status: vi.fn(),
  start: vi.fn(),
  pause: vi.fn(),
  resume: vi.fn(),
  stop: vi.fn(),
  switchDevice: vi.fn(),
  setGain: vi.fn(),
}));
vi.mock("../services/audioService", () => ({ audioService: service, AUDIO_EVENTS: { status: "s", level: "l" } }));

const { audioActions, audioStore, levelStore, resetAudioState } = await import("./audioStore");
const { preferencesStore } = await import("@/features/settings/viewmodels/preferencesStore");

const listening: AudioSnapshot = { ...INITIAL_AUDIO_SNAPSHOT, state: "listening", sessionId: "00112233aabbccdd", device: { id: "d", name: "Desk", isDefault: false } };
const level = (sessionId: string): LevelUpdate => ({ sessionId, rmsDb: -20, peakDb: -6, level: 60, active: true, clipping: false, elapsedMs: 3000 });

beforeEach(() => {
  resetAudioState();
  Object.values(service).forEach((fn) => fn.mockReset());
  audioStore.setState((s) => ({ ...s, runtime: "desktop" }));
});

describe("audio session model", () => {
  it("formats elapsed time and describes levels in words", () => {
    expect(formatElapsed(3_723_000)).toBe("01:02:03");
    expect(describeLevel(null, "idle")).toBe("Not listening.");
    expect(describeLevel({ ...level("x"), clipping: true }, "listening")).toMatch(/Too loud/);
    expect(describeLevel({ ...level("x"), rmsDb: -70 }, "listening")).toMatch(/Very quiet/);
    expect(hasSession("interrupted")).toBe(true);
    expect(hasSession("idle")).toBe(false);
  });
});

describe("audio store", () => {
  it("starts with the saved input and gain", async () => {
    const audio = preferencesStore.getState().preferences.audio;
    service.start.mockResolvedValue(listening);
    await audioActions.start();
    expect(service.start).toHaveBeenCalledWith(audio.deviceId, audio.gain);
    expect(audioStore.getState().snapshot.state).toBe("listening");
    expect(audioStore.getState().busy).toBe(false);
  });

  it("reports a failed start and resyncs from the native session", async () => {
    service.start.mockRejectedValue({ code: "permission_denied", message: "Microphone access is blocked.", retryable: false });
    service.status.mockResolvedValue(INITIAL_AUDIO_SNAPSHOT);
    expect(await audioActions.start()).toBe(false);
    expect(audioStore.getState().error).toMatch(/blocked/);
    expect(service.status).toHaveBeenCalled();
  });

  it("only passes the current session id and ignores calls without one", async () => {
    expect(await audioActions.stop()).toBe(false);
    expect(service.stop).not.toHaveBeenCalled();
    audioStore.setState((s) => ({ ...s, snapshot: listening }));
    service.stop.mockResolvedValue(INITIAL_AUDIO_SNAPSHOT);
    await audioActions.stop();
    expect(service.stop).toHaveBeenCalledWith(listening.sessionId);
  });

  it("clears levels when the session stops", async () => {
    audioStore.setState((s) => ({ ...s, snapshot: listening }));
    levelStore.setState(level(listening.sessionId!));
    service.stop.mockResolvedValue(INITIAL_AUDIO_SNAPSHOT);
    await audioActions.stop();
    expect(levelStore.getState()).toBeNull();
  });

  it("persists the chosen input and switches a live session without restarting", async () => {
    audioStore.setState((s) => ({ ...s, snapshot: listening }));
    service.switchDevice.mockResolvedValue(listening);
    await audioActions.selectDevice("other");
    expect(preferencesStore.getState().preferences.audio.deviceId).toBe("other");
    expect(service.switchDevice).toHaveBeenCalledWith(listening.sessionId, "other");
    expect(service.start).not.toHaveBeenCalled();
  });
});
