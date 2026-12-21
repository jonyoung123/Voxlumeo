"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { ChevronRight, CircleHelp } from "lucide-react";
import type { ReactNode } from "react";
import { LogoLockup, LogoSymbol } from "@/core/components/Logo";
import { APP_TAGLINE } from "@/core/config/app";
import { COMPACT_NAV_ITEMS, NAV_GROUP_LABELS, NAV_ITEMS, findActiveNavItem, type NavGroup, type NavItem } from "@/core/config/navigation";
import { ariaKeys, formatChord } from "@/core/keyboard/shortcuts";
import { useIsMac } from "@/core/keyboard/useIsMac";
import { cn } from "@/core/utils/cn";
import { getGuide } from "@/features/guide/models/guides";
import { OperatorNoticeToast } from "@/features/presentation/views/OperatorNoticeToast";
import { useGuideTopic } from "@/features/guide/viewmodels/useGuideTopic";
import { getSettingsCategory } from "@/features/settings/models/settingsCategories";
import { useSettingsCategory } from "@/features/settings/viewmodels/useSettingsCategory";
import { useNavigationShortcuts } from "../viewmodels/useNavigationShortcuts";
import { SessionCard } from "./SessionCard";
import { StatusIndicators } from "./StatusIndicators";

const SIDEBAR_GROUPS: NavGroup[] = ["live", "library", "output"];

function SidebarLink({ item, current, mac }: { item: NavItem; current: boolean; mac: boolean }) {
  const Icon = item.icon;
  return (
    <Link
      href={item.href}
      aria-current={current ? "page" : undefined}
      aria-keyshortcuts={ariaKeys(item.shortcut.chord, mac)}
      aria-label={item.label}
      title={`${item.label} (${formatChord(item.shortcut.chord, mac).join(" ")})`}
      className={cn(
        "flex min-h-11 items-center gap-3 rounded-button px-3 text-sm font-bold transition-colors rail:justify-center rail:px-0",
        current ? "bg-accent-soft text-accent-fg" : "text-fg-muted hover:bg-sunken hover:text-fg",
      )}
    >
      <Icon aria-hidden className="size-5 shrink-0" />
      <span aria-hidden className="flex-1 truncate rail:hidden">
        {item.label}
      </span>
    </Link>
  );
}

/** Visual location in the header (the page's h1 remains the accessible title). */
function Breadcrumb({ active }: { active: NavItem | undefined }) {
  const { selected: category } = useSettingsCategory();
  const { selected: guide } = useGuideTopic();
  const sub =
    active?.id === "settings" && category
      ? getSettingsCategory(category).label
      : active?.id === "guide" && guide
        ? getGuide(guide).title
        : null;
  const Icon = active?.icon;
  return (
    <p aria-hidden className="hidden min-w-0 flex-1 items-center gap-2 text-sm font-bold sm:flex">
      {Icon ? <Icon className="size-4 shrink-0 text-fg-muted" /> : null}
      <span className={cn("truncate", sub ? "text-fg-muted" : "text-fg")}>{active?.label ?? "Voxlumeo"}</span>
      {sub ? (
        <>
          <ChevronRight className="size-4 shrink-0 text-fg-muted" />
          <span className="truncate text-fg">{sub}</span>
        </>
      ) : null}
    </p>
  );
}

/**
 * Operator application frame. Desktop: grouped sidebar with a session card +
 * status header; on a narrow window with Desktop forced it becomes an icon
 * rail (`rail:`). Compact: header + bottom tab bar. Layout switching is
 * CSS-only (`wide:` / `rail:`) so the first paint is already correct.
 */
export function AppShell({ children }: { children: ReactNode }) {
  const pathname = usePathname();
  const active = findActiveNavItem(pathname);
  useNavigationShortcuts();
  const mac = useIsMac();
  const systemItems = NAV_ITEMS.filter((item) => item.group === "system");
  const guide = NAV_ITEMS.find((item) => item.id === "guide")!;

  return (
    <div className="min-h-dvh wide:grid wide:grid-cols-[15rem_minmax(0,1fr)] rail:grid-cols-[4.5rem_minmax(0,1fr)]">
      <a
        href="#main"
        className="sr-only z-50 rounded-button bg-accent px-4 py-2 font-bold text-on-accent focus:not-sr-only focus:fixed focus:left-3 focus:top-3"
      >
        Skip to content
      </a>

      {/* Desktop sidebar / rail */}
      <aside className="sticky top-0 hidden h-dvh flex-col border-r border-line bg-surface wide:flex">
        <div className="px-5 pb-3 pt-6 rail:px-0 rail:pt-4 rail:text-center">
          <Link href="/" aria-label="Voxlumeo — Live Workspace" className="inline-flex rounded-control">
            <LogoLockup width={132} className="rail:hidden" />
            <LogoSymbol size={32} decorative className="hidden rail:inline-flex" />
          </Link>
          <p className="mt-2 text-xs font-bold text-fg-muted rail:hidden">{APP_TAGLINE}</p>
        </div>

        <nav aria-label="Workspaces" className="flex min-h-0 flex-1 flex-col overflow-y-auto px-3 pb-3 rail:px-2">
          {SIDEBAR_GROUPS.map((group) => (
            <div key={group} className="mt-3 first:mt-1">
              <p
                aria-hidden
                className="px-3 pb-1 text-[0.6875rem] font-bold uppercase tracking-wider text-fg-muted rail:hidden"
              >
                {NAV_GROUP_LABELS[group]}
              </p>
              <ul className="flex flex-col gap-1">
                {NAV_ITEMS.filter((item) => item.group === group).map((item) => (
                  <li key={item.id}>
                    <SidebarLink item={item} current={item.id === active?.id} mac={mac} />
                  </li>
                ))}
              </ul>
            </div>
          ))}

          <ul className="mt-auto flex flex-col gap-1 border-t border-line pt-3">
            {systemItems.map((item) => (
              <li key={item.id}>
                <SidebarLink item={item} current={item.id === active?.id} mac={mac} />
              </li>
            ))}
          </ul>
        </nav>
        <div className="px-3 pb-4 rail:px-2">
          <SessionCard showLiveLink={active?.id !== "live"} />
        </div>
      </aside>

      <div className="flex min-h-dvh min-w-0 flex-col">
        <header className="sticky top-0 z-30 flex min-h-14 items-center gap-3 border-b border-line bg-surface/95 px-4 backdrop-blur wide:px-6 rail:px-4">
          <Link href="/" aria-label="Voxlumeo — Live Workspace" className="rounded-control wide:hidden">
            <LogoSymbol size={28} decorative />
          </Link>
          <Breadcrumb active={active} />
          <StatusIndicators className="ml-auto shrink-0" />
          {/* The Guide isn't in the compact tab bar; reach it from here. */}
          <Link
            href={guide.href}
            aria-label={guide.label}
            aria-current={active?.id === "guide" ? "page" : undefined}
            title={guide.label}
            className={cn(
              "-mr-1 flex size-10 shrink-0 items-center justify-center rounded-button wide:hidden",
              active?.id === "guide" ? "bg-accent-soft text-accent-fg" : "text-fg-muted hover:bg-sunken hover:text-fg",
            )}
          >
            <CircleHelp aria-hidden className="size-5" />
          </Link>
        </header>

        <main
          id="main"
          tabIndex={-1}
          className="@container flex min-w-0 flex-1 flex-col px-4 py-5 pb-28 outline-none wide:px-6 wide:pb-6 rail:px-4"
        >
          {children}
        </main>
      </div>

      <OperatorNoticeToast />

      {/* Compact bottom navigation */}
      <nav
        aria-label="Workspaces"
        className="fixed inset-x-0 bottom-0 z-40 border-t border-line bg-surface/95 pb-[env(safe-area-inset-bottom)] backdrop-blur wide:hidden"
      >
        <ul className="grid grid-cols-6">
          {COMPACT_NAV_ITEMS.map((item) => {
            const current = item.id === active?.id;
            const Icon = item.icon;
            return (
              <li key={item.id} className="min-w-0">
                <Link
                  href={item.href}
                  aria-current={current ? "page" : undefined}
                  // The visible short label must be part of the name (WCAG 2.5.3).
                  aria-label={item.label.includes(item.shortLabel) ? item.label : `${item.shortLabel}: ${item.label}`}
                  className={cn(
                    "flex min-h-14 flex-col items-center justify-center gap-0.5 px-0.5 text-[0.6875rem] font-bold",
                    current ? "text-accent-fg" : "text-fg-muted hover:text-fg",
                  )}
                >
                  <span
                    className={cn(
                      "flex h-7 w-11 items-center justify-center rounded-full transition-colors",
                      current && "bg-accent-soft",
                    )}
                  >
                    <Icon aria-hidden className="size-5" />
                  </span>
                  <span aria-hidden className="max-w-full truncate">
                    {item.shortLabel}
                  </span>
                </Link>
              </li>
            );
          })}
        </ul>
      </nav>
    </div>
  );
}
