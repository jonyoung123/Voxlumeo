import { z } from "zod";
import { invokeCommand } from "@/core/tauri/invoke";
import { audioDeviceSchema, audioSnapshotSchema } from "../models/audioSession";

/** Typed wrappers for the native audio session commands (operator only). */
export const audioService = {
  devices: () => invokeCommand("get_audio_devices", z.array(audioDeviceSchema)),
  status: () => invokeCommand("get_audio_status", audioSnapshotSchema),
  start: (deviceId: string | null, gain: number) =>
    invokeCommand("start_listening", audioSnapshotSchema, { config: { deviceId, gain } }),
  pause: (sessionId: string) => invokeCommand("pause_listening", audioSnapshotSchema, { sessionId }),
  resume: (sessionId: string) => invokeCommand("resume_listening", audioSnapshotSchema, { sessionId }),
  stop: (sessionId: string) => invokeCommand("stop_listening", audioSnapshotSchema, { sessionId }),
  switchDevice: (sessionId: string, deviceId: string | null) =>
    invokeCommand("switch_input_device", audioSnapshotSchema, { sessionId, deviceId }),
  setGain: (gain: number) => invokeCommand("set_input_gain", audioSnapshotSchema, { gain }),
};

export const AUDIO_EVENTS = { status: "audio:status", level: "audio:level" } as const;
