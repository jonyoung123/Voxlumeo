"use client";

import { useRef, type ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import { cn } from "@/core/utils/cn";
import { nextRovingIndex } from "./rovingFocus";

export interface TabItem<T extends string> {
  id: T;
  label: string;
  icon?: LucideIcon;
  /** Optional trailing indicator (e.g. a count or live badge). */
  indicator?: ReactNode;
}

export interface TabListProps<T extends string> {
  label: string;
  idPrefix: string;
  items: readonly TabItem<T>[];
  value: T;
  onChange: (value: T) => void;
  className?: string;
}

export function tabId(prefix: string, id: string) {
  return `${prefix}-tab-${id}`;
}
export function tabPanelId(prefix: string, id: string) {
  return `${prefix}-panel-${id}`;
}

/** WAI-ARIA tablist with automatic activation. Pair with <TabPanel>. */
export function TabList<T extends string>({ label, idPrefix, items, value, onChange, className }: TabListProps<T>) {
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  return (
    <div
      role="tablist"
      aria-label={label}
      className={cn("flex gap-1 rounded-button border border-line bg-sunken p-1", className)}
    >
      {items.map((item, index) => {
        const selected = item.id === value;
        const Icon = item.icon;
        return (
          <button
            key={item.id}
            ref={(el) => {
              refs.current[index] = el;
            }}
            id={tabId(idPrefix, item.id)}
            type="button"
            role="tab"
            aria-selected={selected}
            aria-controls={tabPanelId(idPrefix, item.id)}
            tabIndex={selected ? 0 : -1}
            onClick={() => onChange(item.id)}
            onKeyDown={(event) => {
              const next = nextRovingIndex(event, index, items.length);
              if (next === null) return;
              event.preventDefault();
              refs.current[next]?.focus();
              onChange(items[next].id);
            }}
            className={cn(
              "inline-flex min-h-10 min-w-0 flex-1 items-center justify-center gap-1.5 rounded-[12px] px-2 text-sm font-bold transition-colors",
              selected ? "bg-surface text-fg shadow-card" : "text-fg-muted hover:text-fg",
            )}
          >
            {Icon ? <Icon aria-hidden className="size-4 shrink-0 max-[359px]:hidden" /> : null}
            <span className="truncate">{item.label}</span>
            {item.indicator}
          </button>
        );
      })}
    </div>
  );
}

export interface TabPanelProps {
  idPrefix: string;
  id: string;
  /** Hidden panels stay mounted so their state survives tab switches. */
  active: boolean;
  className?: string;
  children: ReactNode;
}

export function TabPanel({ idPrefix, id, active, className, children }: TabPanelProps) {
  return (
    <div
      role="tabpanel"
      id={tabPanelId(idPrefix, id)}
      aria-labelledby={tabId(idPrefix, id)}
      hidden={!active}
      className={className}
    >
      {children}
    </div>
  );
}
