"use client";

import { useEffect, useState } from "react";
import { listenEvent } from "@/core/tauri/events";
import { getRuntimeKind } from "@/core/tauri/runtime";
import { renderPayloadSchema, type RenderPayload } from "../models/program";
import { PRESENTATION_EVENTS, presentationService as service } from "../services/presentationService";

/** Accept a payload only if it is newer than what is shown (same launch). */
export function acceptPayload(current: RenderPayload | null, next: RenderPayload): boolean {
  if (!current || current.epoch !== next.epoch) return true;
  return next.revision > current.revision;
}

/**
 * The projector window's whole view model. It receives only the approved
 * render payload (never transcripts, previews or settings) and starts blank
 * until the native side says otherwise. It has no operator actions.
 */
export function useAudienceRender(): RenderPayload | null {
  const [payload, setPayload] = useState<RenderPayload | null>(null);

  useEffect(() => {
    if (getRuntimeKind() !== "desktop") return;
    let disposed = false;
    const apply = (next: RenderPayload) => {
      if (!disposed) setPayload((current) => (acceptPayload(current, next) ? next : current));
    };
    const unlisten = listenEvent(PRESENTATION_EVENTS.audienceRender, renderPayloadSchema, apply);
    service.audienceSnapshot().then(apply, () => {
      // Stay blank: never show anything unconfirmed.
    });

    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") void service.leaveAudienceFullscreen().catch(() => {});
    };
    window.addEventListener("keydown", onKey);
    return () => {
      disposed = true;
      unlisten();
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  return payload;
}
