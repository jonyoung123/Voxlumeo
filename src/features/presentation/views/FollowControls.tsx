"use client";

import { Timer, TimerOff } from "lucide-react";
import { Badge } from "@/core/components/Badge";
import { Button } from "@/core/components/Button";
import { isTimed } from "../models/lyricTimeline";
import type { PresentableContent } from "../models/program";
import { adjustFollow, startFollow, stopFollow, useFollow } from "../viewmodels/lyricFollow";

/**
 * Shown only for a live song whose lyrics carry real timing (LRC). The
 * operator syncs by pressing Follow as the current line begins.
 */
export function FollowControls({ content, disabled }: { content: PresentableContent | null; disabled: boolean }) {
  const { anchor } = useFollow();
  if (!isTimed(content)) return null;
  const adjust = anchor ? anchor.adjustMs / 1000 : 0;
  return (
    <div className="flex flex-col gap-2 rounded-control bg-sunken p-2.5">
      {anchor ? (
        <>
          <div className="flex flex-wrap items-center gap-2">
            <Badge tone="live" icon={Timer}>
              Following timing
            </Badge>
            <span className="text-xs tabular-nums text-fg-muted">
              Adjust {adjust > 0 ? "+" : ""}
              {adjust.toFixed(2)} s
            </span>
          </div>
          <div className="flex flex-wrap gap-1.5">
            <Button size="sm" onClick={() => adjustFollow(-250)} aria-label="Lyrics later by a quarter second">
              −0.25 s
            </Button>
            <Button size="sm" onClick={() => adjustFollow(250)} aria-label="Lyrics earlier by a quarter second">
              +0.25 s
            </Button>
            <Button size="sm" icon={TimerOff} onClick={() => stopFollow("Follow timing stopped.")}>
              Stop following
            </Button>
          </div>
          <p className="text-xs text-fg-muted">Moving a line by hand stops following straight away.</p>
        </>
      ) : (
        <>
          <Button size="sm" icon={Timer} className="self-start" disabled={disabled} onClick={() => startFollow()}>
            Follow timing from this line
          </Button>
          <p className="text-xs text-fg-muted">
            This song has timed lyrics. Press as the current line starts in the recording, and the lines will advance with it. Use only for
            a recording, not live singing.
          </p>
        </>
      )}
    </div>
  );
}
