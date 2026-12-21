"use client";

import { useCallback, useEffect, useState } from "react";
import { AppError } from "@/core/errors/appError";
import {
  DEFAULT_OVERLAY_STYLE,
  DEFAULT_PROJECTOR_STYLE,
  type MonitorInfo,
  type OutputStyle,
  type OutputTarget,
} from "../models/program";
import { presentationService as service } from "../services/presentationService";
import { applyStyle, notify, overlayActions, projectorActions, useOutputs } from "./presentationStore";
import { copyText } from "@/core/utils/clipboard";

/** OBS overlay setup: status mirror + explicit operator actions. */
export function useOverlaySetup() {
  const { runtime, overlay } = useOutputs();
  const [portDraft, setPortDraft] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const run = useCallback(async (action: () => Promise<boolean>) => {
    setBusy(true);
    try {
      return await action();
    } finally {
      setBusy(false);
    }
  }, []);

  const port = portDraft ?? String(overlay?.preferredPort ?? 17890);
  const portNumber = Number(port);
  const portValid = /^\d{4,5}$/.test(port) && portNumber >= 1024 && portNumber <= 65535;

  const url = overlay?.url ?? null;
  const copyUrl = useCallback(async () => {
    if (!url) return;
    if (await copyText(url)) notify("Overlay URL copied. Paste it into an OBS Browser source.");
    else notify("Copy didn't work here. Select the URL and copy it manually.", "warning");
  }, [url]);

  return {
    desktop: runtime === "desktop",
    status: overlay,
    busy,
    port,
    portValid,
    setPort: setPortDraft,
    start: (anyPort = false) => run(() => overlayActions.start(anyPort)),
    stop: () => run(overlayActions.stop),
    rotateToken: () => run(overlayActions.rotateToken),
    savePort: () =>
      portValid
        ? run(async () => {
            const ok = await overlayActions.setPort(portNumber);
            if (ok) setPortDraft(null);
            return ok;
          })
        : Promise.resolve(false),
    copyUrl,
  };
}

/** Projector (audience window) setup. */
export function useProjectorSetup() {
  const { runtime, projector } = useOutputs();
  const desktop = runtime === "desktop";
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [monitorId, setMonitorId] = useState<string | null>(null);
  const [fullscreen, setFullscreen] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [version, setVersion] = useState(0);

  useEffect(() => {
    if (!desktop) return;
    let cancelled = false;
    service.monitors().then(
      (list) => {
        if (cancelled) return;
        setMonitors(list);
        setError(null);
      },
      (e) => !cancelled && setError(AppError.from(e).message),
    );
    return () => {
      cancelled = true;
    };
  }, [desktop, version]);

  // Fall back to the first non-primary display (usually the projector).
  const selected =
    monitors.find((m) => m.id === monitorId) ?? monitors.find((m) => !m.primary) ?? monitors[0] ?? null;

  return {
    desktop,
    status: projector,
    monitors,
    selected,
    select: setMonitorId,
    fullscreen,
    setFullscreen,
    error,
    refresh: () => setVersion((v) => v + 1),
    open: () => projectorActions.open(selected?.id ?? null, fullscreen),
    close: projectorActions.close,
  };
}

/**
 * Style editing is a private draft until the operator applies it; only
 * Apply changes the live output (AGENTS.md §10.1).
 */
export function useStyleEditor(target: OutputTarget) {
  const { program, runtime, busy } = useOutputs();
  const live = (target === "overlay" ? program?.overlayStyle : program?.projectorStyle) ??
    (target === "overlay" ? DEFAULT_OVERLAY_STYLE : DEFAULT_PROJECTOR_STYLE);
  const [draft, setDraft] = useState<{ target: OutputTarget; style: OutputStyle } | null>(null);
  const style = draft?.target === target ? draft.style : live;
  const dirty = JSON.stringify(style) !== JSON.stringify(live);

  return {
    desktop: runtime === "desktop",
    busy,
    style,
    live,
    dirty,
    update: (patch: Partial<OutputStyle>) => setDraft({ target, style: { ...style, ...patch } }),
    reset: () => setDraft(null),
    defaults: () => setDraft({ target, style: target === "overlay" ? DEFAULT_OVERLAY_STYLE : DEFAULT_PROJECTOR_STYLE }),
    apply: async () => {
      if (await applyStyle(target, style)) setDraft(null);
    },
  };
}
