"use client";

import { useCallback, useEffect, useState } from "react";
import { AppError } from "@/core/errors/appError";
import { getRuntimeKind } from "@/core/tauri/runtime";
import { createStore, useStore } from "@/core/utils/createStore";
import type { ProviderConsent, ProvidersSnapshot } from "../models/providers";
import { providerService } from "../services/providerService";

interface ProvidersState {
  snapshot: ProvidersSnapshot | null;
  error: string | null;
}

/** Shared by Music and Settings; loaded on first use, not persisted here. */
export const providersStore = createStore<ProvidersState>({ snapshot: null, error: null });

let loading: Promise<void> | null = null;
function load(): Promise<void> {
  loading ??= providerService.get().then(
    (snapshot) => providersStore.setState({ snapshot, error: null }),
    (error) => {
      loading = null;
      providersStore.setState((s) => ({ ...s, error: AppError.from(error).message }));
    },
  );
  return loading;
}

/** Forget the loaded snapshot (tests; it is reloaded on next use). */
export function resetProviders(): void {
  loading = null;
  providersStore.setState({ snapshot: null, error: null });
}

export function useProviders() {
  const state = useStore(providersStore);
  const desktop = getRuntimeKind() === "desktop";
  useEffect(() => {
    if (desktop) void load();
  }, [desktop]);

  const setConsent = useCallback(async (patch: Partial<ProviderConsent>) => {
    const current = providersStore.getState().snapshot?.consent ?? { lyricsOnline: false, musicFingerprint: false, autoIdentify: false, onlineBible: false };
    try {
      const next = { ...current, ...patch };
      // Automatic identification never outlives fingerprint consent.
      if (!next.musicFingerprint) next.autoIdentify = false;
      const snapshot = await providerService.setConsent(next);
      providersStore.setState({ snapshot, error: null });
    } catch (error) {
      providersStore.setState((s) => ({ ...s, error: AppError.from(error).message }));
    }
  }, []);

  return {
    desktop,
    consent: state.snapshot?.consent ?? null,
    songrec: state.snapshot?.songrec ?? null,
    error: state.error,
    setConsent,
  };
}

export type Load<T> = { state: "idle" } | { state: "loading" } | { state: "ready"; value: T } | { state: "error"; message: string };

/** A one-shot async action with honest loading/error states. */
export function useAction<A extends unknown[], T>(run: (...args: A) => Promise<T>) {
  const [result, setResult] = useState<Load<T>>({ state: "idle" });
  const start = useCallback(
    async (...args: A) => {
      setResult({ state: "loading" });
      try {
        const value = await run(...args);
        setResult({ state: "ready", value });
        return value;
      } catch (error) {
        setResult({ state: "error", message: AppError.from(error).message });
        return null;
      }
    },
    [run],
  );
  const reset = useCallback(() => setResult({ state: "idle" }), []);
  return { result, start, reset };
}
