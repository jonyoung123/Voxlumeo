"use client";

import { useCallback, useEffect, useState } from "react";
import { AppError } from "@/core/errors/appError";
import { listenEvent } from "@/core/tauri/events";
import { getRuntimeKind } from "@/core/tauri/runtime";
import { createStore, useStore } from "@/core/utils/createStore";
import { isValidNdiSourceName, ndiStatusSchema, type NdiResolution, type NdiStatus } from "../models/ndi";
import { NDI_EVENTS, ndiService, type NdiPage } from "../services/ndiService";

interface NdiState {
  status: NdiStatus | null;
  busy: boolean;
  error: string | null;
}

export const ndiStore = createStore<NdiState>({ status: null, busy: false, error: null });

let loading: Promise<void> | null = null;

function load(): Promise<void> {
  loading ??= ndiService.status().then(
    (status) => ndiStore.setState((s) => ({ ...s, status })),
    (error) => {
      loading = null;
      ndiStore.setState((s) => ({ ...s, error: AppError.from(error).message }));
    },
  );
  return loading;
}

/** Forget loaded state (tests). */
export function resetNdi(): void {
  loading = null;
  ndiStore.setState({ status: null, busy: false, error: null });
}

/**
 * Status mirror for the native NDI source plus explicit operator actions.
 * The source shows exactly what the OBS overlay shows (same approved
 * payload and style); it never changes the program.
 */
export function useNdiOutput() {
  const state = useStore(ndiStore);
  const desktop = getRuntimeKind() === "desktop";
  const [nameDraft, setNameDraft] = useState<string | null>(null);

  useEffect(() => {
    if (!desktop) return;
    void load();
    return listenEvent(NDI_EVENTS.status, ndiStatusSchema, (status) => ndiStore.setState((s) => ({ ...s, status })));
  }, [desktop]);

  const run = useCallback(async (action: () => Promise<NdiStatus>) => {
    ndiStore.setState((s) => ({ ...s, busy: true, error: null }));
    try {
      const status = await action();
      ndiStore.setState((s) => ({ ...s, status, busy: false }));
      return true;
    } catch (error) {
      // Refresh so the panel shows the native reason (e.g. runtime missing).
      loading = null;
      ndiStore.setState((s) => ({ ...s, busy: false, error: AppError.from(error).message }));
      void load();
      return false;
    }
  }, []);

  const status = state.status;
  const sourceName = nameDraft ?? status?.config.sourceName ?? "Voxlumeo Program";
  const nameValid = isValidNdiSourceName(sourceName);
  const resolution = status?.config.resolution ?? "hd1080";

  return {
    desktop,
    status,
    runtimeFound: status?.runtimeFound ?? false,
    running: status?.running ?? false,
    receivers: status?.receivers ?? 0,
    busy: state.busy,
    error: state.error,
    sourceName,
    nameValid,
    nameDirty: nameDraft !== null && nameDraft.trim() !== status?.config.sourceName,
    setSourceName: setNameDraft,
    resolution,
    start: () => run(ndiService.start),
    stop: () => run(ndiService.stop),
    saveName: async () => {
      if (!nameValid) return false;
      const ok = await run(() => ndiService.configure(sourceName.trim(), resolution));
      if (ok) setNameDraft(null);
      return ok;
    },
    setResolution: (next: NdiResolution) => run(() => ndiService.configure(status?.config.sourceName ?? sourceName.trim(), next)),
    recheck: () => {
      loading = null;
      void load();
    },
    openPage: (page: NdiPage) => {
      ndiService.openPage(page).catch((error) => ndiStore.setState((s) => ({ ...s, error: AppError.from(error).message })));
    },
  };
}
