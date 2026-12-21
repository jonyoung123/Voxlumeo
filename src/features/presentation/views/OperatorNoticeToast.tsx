"use client";

import { useEffect } from "react";
import { AlertTriangle, CheckCircle2, X } from "lucide-react";
import { IconButton } from "@/core/components/Button";
import { cn } from "@/core/utils/cn";
import { dismissNotice, useOperatorNotice } from "../viewmodels/presentationStore";

const AUTO_HIDE_MS = 6000;

/**
 * Non-modal confirmation of output actions ("Live: John 3:16", "Output is
 * locked"). Announced politely; never takes focus.
 */
export function OperatorNoticeToast() {
  const notice = useOperatorNotice();

  useEffect(() => {
    if (!notice || notice.tone === "warning") return;
    const timer = window.setTimeout(dismissNotice, AUTO_HIDE_MS);
    return () => window.clearTimeout(timer);
  }, [notice]);

  return (
    <div
      role="status"
      aria-live="polite"
      className="pointer-events-none fixed inset-x-3 bottom-20 z-40 flex justify-center wide:bottom-4 wide:left-auto wide:right-4"
    >
      {notice ? (
        <div
          key={notice.id}
          className={cn(
            "pointer-events-auto flex max-w-md items-start gap-2 rounded-card border px-3 py-2 text-sm shadow-card",
            notice.tone === "warning" ? "border-warning-fg/30 bg-warning-soft text-fg" : "border-line bg-surface text-fg",
          )}
        >
          {notice.tone === "warning" ? (
            <AlertTriangle aria-hidden className="mt-0.5 size-4 shrink-0 text-warning-fg" />
          ) : (
            <CheckCircle2 aria-hidden className="mt-0.5 size-4 shrink-0 text-accent-fg" />
          )}
          <p className="min-w-0 flex-1">{notice.message}</p>
          <IconButton icon={X} label="Dismiss message" variant="ghost" size="sm" onClick={dismissNotice} />
        </div>
      ) : null}
    </div>
  );
}
