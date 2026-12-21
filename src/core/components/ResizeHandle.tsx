"use client";

import { useRef, type KeyboardEvent, type PointerEvent } from "react";
import { cn } from "@/core/utils/cn";

export interface ResizeHandleProps {
  /** e.g. "Resize Live input". */
  label: string;
  /** Current width of the column this handle resizes (rem). */
  value: number;
  min: number;
  max: number;
  /** 1: dragging right widens the column (it is on the left); -1: dragging left widens it. */
  direction: 1 | -1;
  /** While dragging or stepping: the new width (rem). */
  onResize: (width: number) => void;
  /** The drag ended (save it). */
  onCommit: () => void;
  /** Double-click: back to the default width. */
  onReset: () => void;
  className?: string;
}

function remPx(): number {
  return parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
}

/**
 * A draggable divider between two columns. Also a keyboard control: focus it
 * and use the arrow keys (Shift for bigger steps); double-click resets.
 */
export function ResizeHandle({ label, value, min, max, direction, onResize, onCommit, onReset, className }: ResizeHandleProps) {
  const drag = useRef<{ x: number; start: number; px: number } | null>(null);

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { x: e.clientX, start: value, px: remPx() };
  };
  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return;
    onResize(d.start + ((e.clientX - d.x) / d.px) * direction);
  };
  const end = (e: PointerEvent<HTMLDivElement>) => {
    if (!drag.current) return;
    drag.current = null;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
    onCommit();
  };
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = e.shiftKey ? 4 : 1;
    const moves: Record<string, number> = { ArrowRight: step * direction, ArrowLeft: -step * direction };
    if (e.key in moves) {
      e.preventDefault();
      onResize(value + moves[e.key]);
      onCommit();
    } else if (e.key === "Home" || e.key === "End") {
      e.preventDefault();
      onResize(e.key === "Home" ? min : max);
      onCommit();
    }
  };

  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={Math.round(value)}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuetext={`${Math.round(value)} rem wide`}
      tabIndex={0}
      title={`${label}: drag, or use the arrow keys. Double-click to reset.`}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={end}
      onPointerCancel={end}
      onKeyDown={onKeyDown}
      onDoubleClick={onReset}
      className={cn(
        "group relative flex cursor-col-resize touch-none items-center justify-center rounded-full outline-none select-none",
        className,
      )}
    >
      <span
        aria-hidden
        className="h-12 w-1 rounded-full bg-line-strong transition-colors group-hover:bg-accent group-focus-visible:bg-accent group-active:bg-accent motion-reduce:transition-none"
      />
    </div>
  );
}
