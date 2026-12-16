"use client";

import { ChevronLeft, ChevronRight, type LucideIcon } from "lucide-react";
import { useEffect, useRef, type ReactNode, type Ref } from "react";
import { cn } from "@/core/utils/cn";
import { Badge, type BadgeTone } from "./Badge";

export interface MasterDetailItem<T extends string> {
  id: T;
  label: string;
  icon: LucideIcon;
  summary?: string;
  badge?: { label: string; tone?: BadgeTone };
}

export interface MasterDetailProps<T extends string> {
  /** Accessible name of the list's navigation landmark. */
  listLabel: string;
  backLabel: string;
  items: readonly MasterDetailItem<T>[];
  /** Explicit selection (from the URL hash), or null. */
  selected: T | null;
  /** Shown in the wide two-pane view when nothing is explicitly selected. */
  fallback: T;
  onSelect: (id: T | null) => void;
  /** Render the detail panel. Attach `headingRef` to its focusable heading. */
  children: (active: T, headingRef: Ref<HTMLHeadingElement>) => ReactNode;
  /** Extra content under the list (e.g. a related link). */
  listFooter?: ReactNode;
}

function isHidden(element: HTMLElement | null): boolean {
  return !element || element.offsetParent === null;
}

/**
 * List + detail. Wide container: list beside one panel. Narrow container:
 * list → panel with a back link. Focus moves to the panel heading when the
 * list is replaced, and back to the originating item on return.
 * Must sit inside an `@container` (the app's <main> is one).
 */
export function MasterDetail<T extends string>({
  listLabel,
  backLabel,
  items,
  selected,
  fallback,
  onSelect,
  children,
  listFooter,
}: MasterDetailProps<T>) {
  const active = selected ?? fallback;
  const listRef = useRef<HTMLElement>(null);
  const headingRef = useRef<HTMLHeadingElement>(null);
  const linkRefs = useRef(new Map<T, HTMLAnchorElement>());
  const previous = useRef<T | null>(selected);

  useEffect(() => {
    const before = previous.current;
    previous.current = selected;
    if (before === selected) return;
    if (selected && before === null && isHidden(listRef.current)) headingRef.current?.focus();
    if (!selected && before) linkRefs.current.get(before)?.focus();
  }, [selected]);

  return (
    <div className="grid items-start gap-6 @2xl:grid-cols-[15rem_minmax(0,1fr)] @4xl:grid-cols-[17rem_minmax(0,1fr)]">
      <nav
        ref={listRef}
        aria-label={listLabel}
        className={cn("min-w-0 @2xl:sticky @2xl:top-20", selected ? "hidden @2xl:block" : "block")}
      >
        <ul className="flex flex-col gap-1 rounded-card border border-line bg-surface p-1.5 shadow-card">
          {items.map(({ id, label, icon: Icon, summary, badge }) => {
            const current = id === active;
            return (
              <li key={id}>
                <a
                  ref={(el) => {
                    if (el) linkRefs.current.set(id, el);
                    else linkRefs.current.delete(id);
                  }}
                  href={`#${id}`}
                  aria-current={current && selected ? "true" : undefined}
                  onClick={(event) => {
                    if (event.metaKey || event.ctrlKey || event.shiftKey || event.button !== 0) return;
                    event.preventDefault();
                    onSelect(id);
                  }}
                  className={cn(
                    "group flex min-h-14 items-center gap-3 rounded-button px-3 py-2 transition-colors hover:bg-sunken",
                    // Without an explicit choice, only the wide two-pane view highlights the fallback.
                    current && (selected ? "bg-accent-soft hover:bg-accent-soft" : "@2xl:bg-accent-soft"),
                  )}
                >
                  <span
                    className={cn(
                      "flex size-9 shrink-0 items-center justify-center rounded-control bg-sunken text-fg-muted",
                      current && (selected ? "bg-surface text-accent-fg" : "@2xl:bg-surface @2xl:text-accent-fg"),
                    )}
                  >
                    <Icon aria-hidden className="size-4.5" />
                  </span>
                  <span className="flex min-w-0 flex-1 flex-col">
                    <span className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-0.5">
                      <span className="min-w-0 text-sm font-bold text-fg [overflow-wrap:anywhere]">{label}</span>
                      {badge ? (
                        <Badge tone={badge.tone ?? "warning"} className="shrink-0 px-1.5 text-[0.625rem]">
                          {badge.label}
                        </Badge>
                      ) : null}
                    </span>
                    {summary ? <span className="truncate text-xs text-fg-muted">{summary}</span> : null}
                  </span>
                  <ChevronRight aria-hidden className="size-4 shrink-0 text-fg-muted @2xl:hidden" />
                </a>
              </li>
            );
          })}
        </ul>
        {listFooter}
      </nav>

      <div className={cn("min-w-0 flex-col gap-4", selected ? "flex" : "hidden @2xl:flex")}>
        <a
          href="#"
          onClick={(event) => {
            event.preventDefault();
            onSelect(null);
          }}
          className="inline-flex min-h-10 items-center gap-1 self-start rounded-control pr-2 text-sm font-bold text-accent-fg @2xl:hidden"
        >
          <ChevronLeft aria-hidden className="size-4" />
          {backLabel}
        </a>
        {children(active, headingRef)}
      </div>
    </div>
  );
}
