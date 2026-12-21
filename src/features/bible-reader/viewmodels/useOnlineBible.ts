"use client";

import { useCallback, useEffect } from "react";
import { AppError } from "@/core/errors/appError";
import { getRuntimeKind } from "@/core/tauri/runtime";
import { createStore, useStore } from "@/core/utils/createStore";
import { useProviders } from "@/features/music/viewmodels/useProviders";
import type { OnlineBibleSnapshot, OnlineVersion } from "../models/onlineBible";
import { onlineBibleService } from "../services/onlineBibleService";

interface OnlineBibleState {
  snapshot: OnlineBibleSnapshot | null;
  versions: OnlineVersion[] | null;
  busy: boolean;
  error: string | null;
}

/** Session-only: the version list and status are never written to disk. */
export const onlineBibleStore = createStore<OnlineBibleState>({ snapshot: null, versions: null, busy: false, error: null });

let loading: Promise<void> | null = null;
let versionsLoading: Promise<void> | null = null;

function report(error: unknown) {
  onlineBibleStore.setState((s) => ({ ...s, busy: false, error: AppError.from(error).message }));
}

function loadStatus(): Promise<void> {
  loading ??= onlineBibleService.status().then(
    (snapshot) => onlineBibleStore.setState((s) => ({ ...s, snapshot })),
    (error) => {
      loading = null;
      report(error);
    },
  );
  return loading;
}

function loadVersions(refresh = false): Promise<void> {
  if (refresh) versionsLoading = null;
  versionsLoading ??= onlineBibleService.versions(refresh).then(
    (versions) => onlineBibleStore.setState((s) => ({ ...s, versions, error: null })),
    (error) => {
      versionsLoading = null;
      report(error);
    },
  );
  return versionsLoading;
}

/** Forget loaded state (tests; reloaded on next use). */
export function resetOnlineBible(): void {
  loading = null;
  versionsLoading = null;
  onlineBibleStore.setState({ snapshot: null, versions: null, busy: false, error: null });
}

export function useOnlineBible() {
  const state = useStore(onlineBibleStore);
  const providers = useProviders();
  const desktop = getRuntimeKind() === "desktop";
  const enabled = providers.consent?.onlineBible ?? false;
  const keySaved = state.snapshot?.keySaved ?? false;

  useEffect(() => {
    if (desktop) void loadStatus();
  }, [desktop]);

  useEffect(() => {
    if (desktop && enabled && keySaved) void loadVersions();
  }, [desktop, enabled, keySaved]);

  const run = useCallback(async (action: () => Promise<OnlineBibleSnapshot>) => {
    onlineBibleStore.setState((s) => ({ ...s, busy: true, error: null }));
    try {
      const snapshot = await action();
      versionsLoading = null;
      onlineBibleStore.setState((s) => ({ ...s, snapshot, versions: null, busy: false }));
      return true;
    } catch (error) {
      report(error);
      return false;
    }
  }, []);

  const setEnabled = useCallback(
    async (next: boolean) => {
      await providers.setConsent({ onlineBible: next });
      if (!next) {
        versionsLoading = null;
        onlineBibleStore.setState((s) => ({ ...s, versions: null }));
      }
      loading = null;
      await loadStatus();
    },
    [providers],
  );

  return {
    desktop,
    enabled,
    consentLoaded: providers.consent !== null,
    keySaved,
    callsThisSession: state.snapshot?.callsThisSession ?? 0,
    /** Available only when on and a key is saved. */
    versions: enabled && keySaved ? state.versions : null,
    busy: state.busy,
    error: state.error ?? providers.error,
    setEnabled,
    saveKey: (key: string) => run(() => onlineBibleService.saveKey(key)),
    removeKey: () => run(() => onlineBibleService.removeKey()),
    refreshVersions: () => loadVersions(true),
    openPage: (page: "home" | "keys") => {
      onlineBibleService.openPage(page).catch(report);
    },
  };
}
