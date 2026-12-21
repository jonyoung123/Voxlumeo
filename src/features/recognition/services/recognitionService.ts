import { z } from "zod";
import { invokeCommand } from "@/core/tauri/invoke";
import {
  modelInfoSchema,
  recognitionSnapshotSchema,
  recognitionStatusSchema,
  suggestionsSnapshotSchema,
  type CandidateStatus,
  type NativeFocus,
} from "../models/recognition";

/** Typed wrappers for the native recognition commands (operator only). */
export const recognitionService = {
  snapshot: () => invokeCommand("get_recognition_snapshot", recognitionSnapshotSchema),
  setFocus: (focus: NativeFocus) => invokeCommand("set_recognition_focus", recognitionStatusSchema, { focus }),
  setEdition: (edition: string) => invokeCommand("set_recognition_edition", recognitionStatusSchema, { edition }),
  setPaused: (paused: boolean) => invokeCommand("set_suggestions_paused", recognitionStatusSchema, { paused }),
  /** "Wrong song": forget the identified recording and identify again from new music. */
  rejectIdentifiedSong: () => invokeCommand("reject_identified_song", recognitionStatusSchema),
  dismiss: (candidateId: string) => invokeCommand("dismiss_candidate", suggestionsSnapshotSchema, { candidateId }),
  snooze: (candidateId: string) => invokeCommand("snooze_candidate", suggestionsSnapshotSchema, { candidateId }),
  mark: (candidateId: string, status: CandidateStatus) =>
    invokeCommand("mark_candidate", suggestionsSnapshotSchema, { candidateId, status }),
  models: () => invokeCommand("get_speech_models", z.array(modelInfoSchema)),
  installModel: (modelId: string) => invokeCommand("install_speech_model", modelInfoSchema, { modelId }),
  cancelInstall: (modelId: string) => invokeCommand("cancel_speech_model_install", z.null(), { modelId }),
  removeModel: (modelId: string) => invokeCommand("remove_speech_model", z.array(modelInfoSchema), { modelId }),
};

export const RECOGNITION_EVENTS = {
  status: "recognition:status",
  transcript: "transcript:updated",
  suggestions: "suggestions:updated",
  model: "model:progress",
} as const;
