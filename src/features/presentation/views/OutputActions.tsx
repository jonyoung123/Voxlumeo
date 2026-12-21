"use client";

import Link from "next/link";
import { Eye, ListPlus, Send } from "lucide-react";
import { Button } from "@/core/components/Button";
import { cn } from "@/core/utils/cn";
import type { ContentRef } from "../models/program";
import { goLive, previewContent, queueContent, useOutputs } from "../viewmodels/presentationStore";

export interface OutputActionsProps {
  contentRef: ContentRef | null;
  title: string;
  subtitle?: string;
  className?: string;
  /** Show the explicit Go live action (hidden where only preparing makes sense). */
  allowGoLive?: boolean;
}

/**
 * The reader → output bridge: Preview (private), Queue (approved for
 * later) and Go live (explicit, changes the audience output). Readers never
 * call output services directly.
 */
export function OutputActions({ contentRef, title, subtitle = "", className, allowGoLive = true }: OutputActionsProps) {
  const { runtime, busy, program } = useOutputs();
  const desktop = runtime === "desktop";
  const disabled = !contentRef || !desktop;
  const locked = program?.locked ?? false;

  return (
    <div className={cn("flex flex-wrap items-center gap-2", className)}>
      <Button
        size="sm"
        icon={Eye}
        disabled={disabled}
        onClick={() => contentRef && void previewContent(contentRef)}
      >
        Preview
      </Button>
      <Button
        size="sm"
        variant="ghost"
        icon={ListPlus}
        disabled={disabled}
        onClick={() => contentRef && queueContent(contentRef, title, subtitle)}
      >
        Queue
      </Button>
      {allowGoLive ? (
        <Button
          size="sm"
          variant="live"
          icon={Send}
          disabled={disabled || busy || locked}
          title={locked ? "Output is locked" : "Show this to your audience now"}
          onClick={() => contentRef && void goLive(contentRef, title)}
        >
          Go live
        </Button>
      ) : null}
      {!desktop && runtime !== "unknown" ? (
        <span className="text-xs text-fg-muted">Presenting needs the Voxlumeo desktop app.</span>
      ) : (
        <Link href="/presentation" className="text-xs font-bold text-accent-fg underline-offset-4 hover:underline">
          Open Presentation
        </Link>
      )}
    </div>
  );
}
