"use client";

import { Hand, Radio } from "lucide-react";
import { Badge } from "@/core/components/Badge";
import { Switch } from "@/core/components/Switch";
import type { PresentableContent } from "../models/program";
import { setFollowAlong, useFollowAlong } from "../viewmodels/followAlong";

/**
 * Follow along for a live song or Scripture passage: Voxlumeo moves the
 * output to the line or verse it hears. The operator turns it on; any change
 * they make holds it off for 5 seconds.
 */
export function FollowAlongControls({ content, disabled }: { content: PresentableContent; disabled: boolean }) {
  const { enabled, view } = useFollowAlong();
  if (content.kind === "book") return null;
  return (
    <div className="flex flex-col gap-2 rounded-control bg-sunken p-2.5">
      <Switch
        label="Follow along"
        description={
          content.kind === "song"
            ? "Finds the line being sung and moves with it; with timed lyrics it then follows the recording's timing. Change anything yourself and it waits 5 seconds."
            : "Moves to the verse being read, to the end of the chapter. Change anything yourself and it waits 5 seconds."
        }
        checked={enabled}
        disabled={disabled}
        onChange={(on) => void setFollowAlong(on)}
      />
      <div role="status" aria-live="polite" className="text-xs">
        {view.state === "following" ? (
          <Badge tone="live" icon={Radio}>
            Following
          </Badge>
        ) : view.state === "timing" ? (
          <span className="flex flex-wrap items-center gap-2 text-fg-muted">
            <Badge tone="live" icon={Radio}>
              Following
            </Badge>
            Line found; moving with the recording&apos;s timing.
          </span>
        ) : view.state === "yourTurn" ? (
          <span className="flex flex-wrap items-center gap-2 text-fg-muted">
            <Badge tone="warning" icon={Hand}>
              You have control
            </Badge>
            Following again in {view.seconds} s
          </span>
        ) : view.state === "paused" ? (
          <span className="text-fg-muted">{view.reason}</span>
        ) : null}
      </div>
    </div>
  );
}
