"use client";

import { useAudienceRender } from "../viewmodels/useAudienceRender";
import { DEFAULT_PROJECTOR_STYLE } from "../models/program";
import { StageRenderer } from "./StageRenderer";

/**
 * Projector output. No operator UI, no app chrome, no loading or error text:
 * blank (stage colour) until an approved payload arrives.
 */
export function AudienceView() {
  const payload = useAudienceRender();
  return (
    <main className="fixed inset-0 cursor-none overflow-hidden bg-stage">
      <StageRenderer
        fill
        payload={payload ?? { visible: false, lines: [], meta: null, style: DEFAULT_PROJECTOR_STYLE }}
      />
    </main>
  );
}
