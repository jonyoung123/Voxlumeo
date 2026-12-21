"use client";

import { useEffect } from "react";
import { AppError } from "@/core/errors/appError";
import { listenEvent } from "@/core/tauri/events";
import { getRuntimeKind } from "@/core/tauri/runtime";
import { createStore, useStore } from "@/core/utils/createStore";
import { goLive, notify, previewContent, queueContent } from "@/features/presentation/viewmodels/presentationStore";
import { preferencesStore } from "@/features/settings/viewmodels/preferencesStore";
import {
  EMPTY_SUGGESTIONS,
  EMPTY_TRANSCRIPT,
  modelInfoSchema,
  recognitionStatusSchema,
  suggestionsSnapshotSchema,
  toNativeFocus,
  transcriptSnapshotSchema,
  type Alternative,
  type Candidate,
  type CandidateStatus,
  type ModelInfo,
  type RecognitionStatus,
  type SuggestionsSnapshot,
  type TranscriptSnapshot,
} from "../models/recognition";
import { RECOGNITION_EVENTS, recognitionService as service } from "../services/recognitionService";
import { localEditionFor } from "@/features/bible-reader/models/onlineBible";
import { recognitionFocusStore } from "./useRecognitionFocus";

/**
 * Root-level mirror of the native recognition coordinator: status,
 * rolling transcript, suggestion queue and speech models. Session-only;
 * nothing here is persisted.
 */
export interface RecognitionState {
  runtime: "unknown" | "browser" | "desktop";
  status: RecognitionStatus | null;
  transcript: TranscriptSnapshot;
  suggestions: SuggestionsSnapshot;
  models: ModelInfo[] | null;
}

const INITIAL: RecognitionState = {
  runtime: "unknown",
  status: null,
  transcript: EMPTY_TRANSCRIPT,
  suggestions: EMPTY_SUGGESTIONS,
  models: null,
};

export const recognitionStore = createStore<RecognitionState>(INITIAL);

export function useRecognition(): RecognitionState {
  return useStore(recognitionStore, () => INITIAL);
}

function setModel(info: ModelInfo): void {
  recognitionStore.setState((s) => ({
    ...s,
    models: s.models ? s.models.map((m) => (m.id === info.id ? info : m)) : [info],
  }));
}

function report(error: unknown): void {
  notify(AppError.from(error).message, "warning");
}

/** Mount once in the operator root. Forwards focus and edition to native. */
export function useRecognitionSync(): void {
  useEffect(() => {
    const runtime = getRuntimeKind();
    recognitionStore.setState((s) => ({ ...s, runtime }));
    if (runtime !== "desktop") return;
    let cancelled = false;
    service.snapshot().then(
      (snap) =>
        !cancelled &&
        recognitionStore.setState((s) => ({
          ...s,
          status: snap.status,
          transcript: snap.transcript,
          suggestions: snap.suggestions,
        })),
      () => undefined,
    );
    service.models().then((models) => !cancelled && recognitionStore.setState((s) => ({ ...s, models })), () => undefined);

    // The operator's focus and reading edition drive the engine.
    let focusKey = "";
    const pushFocus = () => {
      const focus = toNativeFocus(recognitionFocusStore.getState());
      const key = JSON.stringify(focus);
      if (key === focusKey) return;
      focusKey = key;
      service.setFocus(focus).then((status) => recognitionStore.setState((s) => ({ ...s, status })), report);
    };
    let edition = "";
    const pushEdition = () => {
      // Online versions are display only: matching stays on a bundled edition.
      const next = localEditionFor(preferencesStore.getState().preferences.reading.edition);
      if (next === edition) return;
      edition = next;
      service.setEdition(next).then((status) => recognitionStore.setState((s) => ({ ...s, status })), () => undefined);
    };
    pushFocus();
    pushEdition();

    const stops = [
      recognitionFocusStore.subscribe(pushFocus),
      preferencesStore.subscribe(pushEdition),
      listenEvent(RECOGNITION_EVENTS.status, recognitionStatusSchema, (status) =>
        recognitionStore.setState((s) => ({ ...s, status })),
      ),
      listenEvent(RECOGNITION_EVENTS.transcript, transcriptSnapshotSchema, (transcript) =>
        recognitionStore.setState((s) => ({ ...s, transcript })),
      ),
      listenEvent(RECOGNITION_EVENTS.suggestions, suggestionsSnapshotSchema, (suggestions) =>
        recognitionStore.setState((s) => ({ ...s, suggestions })),
      ),
      listenEvent(RECOGNITION_EVENTS.model, modelInfoSchema, setModel),
    ];
    return () => {
      cancelled = true;
      stops.forEach((stop) => stop());
    };
  }, []);
}

function applySuggestions(suggestions: SuggestionsSnapshot): void {
  recognitionStore.setState((s) => ({ ...s, suggestions }));
}

async function mark(candidate: Candidate, status: CandidateStatus): Promise<void> {
  try {
    applySuggestions(await service.mark(candidate.id, status));
  } catch {
    // The suggestion may have expired or the session ended; the operator's
    // action on the content itself already happened.
  }
}

/**
 * Operator actions on suggestions. Only `goLive` changes what the audience
 * sees, and only because the operator chose it.
 */
export const suggestionActions = {
  preview: async (candidate: Candidate, alternative?: Alternative) => {
    const ok = await previewContent(alternative?.content ?? candidate.content);
    if (ok) await mark(candidate, "previewed");
    return ok;
  },
  queue: async (candidate: Candidate, alternative?: Alternative) => {
    const ok = queueContent(
      alternative?.content ?? candidate.content,
      alternative?.title ?? candidate.title,
      candidate.subtitle,
    );
    if (ok) await mark(candidate, "queued");
    return ok;
  },
  goLive: async (candidate: Candidate, alternative?: Alternative) => {
    const ok = await goLive(alternative?.content ?? candidate.content, alternative?.title ?? candidate.title);
    if (ok) await mark(candidate, "live");
    return ok;
  },
  dismiss: async (candidate: Candidate) => {
    try {
      applySuggestions(await service.dismiss(candidate.id));
      // The native side treats this as "wrong song" and identifies again.
      if (candidate.method === "recording") notify("Dismissed. Listening for the next lines to identify the song again.");
    } catch (error) {
      report(error);
    }
  },
  /** The identified recording is wrong: identify again from the next stretch of music. */
  rejectIdentifiedSong: async () => {
    try {
      const status = await service.rejectIdentifiedSong();
      recognitionStore.setState((s) => ({ ...s, status }));
      notify("Marked as the wrong song. Listening for the next lines to identify it again.");
    } catch (error) {
      report(error);
    }
  },
  snooze: async (candidate: Candidate) => {
    try {
      applySuggestions(await service.snooze(candidate.id));
      notify(`Snoozed for 3 minutes: ${candidate.title}`);
    } catch (error) {
      report(error);
    }
  },
  setPaused: async (paused: boolean) => {
    try {
      const status = await service.setPaused(paused);
      recognitionStore.setState((s) => ({ ...s, status }));
    } catch (error) {
      report(error);
    }
  },
};

export const modelActions = {
  install: async (id: string) => {
    try {
      setModel(await service.installModel(id));
    } catch (error) {
      report(error);
    }
  },
  cancel: async (id: string) => {
    try {
      await service.cancelInstall(id);
    } catch (error) {
      report(error);
    }
  },
  remove: async (id: string) => {
    try {
      const models = await service.removeModel(id);
      recognitionStore.setState((s) => ({ ...s, models }));
    } catch (error) {
      report(error);
    }
  },
};

/** Test helper. */
export function resetRecognitionState(): void {
  recognitionStore.setState(INITIAL);
}

/** The first pending (not yet acted on) suggestion in ranked order. */
export function topSuggestion(): Candidate | undefined {
  const { candidates } = recognitionStore.getState().suggestions;
  return candidates.find((c) => c.status === "pending") ?? candidates[0];
}
