import {
  BookOpen,
  CircleHelp,
  Library,
  MonitorPlay,
  Music,
  Radio,
  Settings,
  type LucideIcon,
} from "lucide-react";
import type { ShortcutDefinition } from "@/core/keyboard/shortcuts";

export type NavGroup = "live" | "library" | "output" | "system";

export const NAV_GROUP_LABELS: Record<NavGroup, string> = {
  live: "Live",
  library: "Library",
  output: "Output",
  system: "System",
};

export interface NavItem {
  id: string;
  group: NavGroup;
  href: string;
  label: string;
  /** Short label for the compact (mobile) tab bar. */
  shortLabel: string;
  description: string;
  icon: LucideIcon;
  shortcut: ShortcutDefinition;
  /** Shown in the compact bottom tab bar (default true). Others are reachable from the header. */
  inCompactBar?: boolean;
}

function navShortcut(id: string, label: string, digit: number): ShortcutDefinition {
  return {
    id: `navigate.${id}`,
    label: `Go to ${label}`,
    chord: { code: `Digit${digit}`, alt: true },
    affectsAudience: false,
  };
}

/**
 * Primary workspaces. Navigating never starts/stops listening, changes the
 * recognition focus or alters program output.
 */
export const NAV_ITEMS: readonly NavItem[] = [
  {
    id: "live",
    group: "live",
    href: "/",
    label: "Live Workspace",
    shortLabel: "Live",
    description: "Listen, review suggestions and control output",
    icon: Radio,
    shortcut: navShortcut("live", "Live Workspace", 1),
  },
  {
    id: "music",
    group: "library",
    href: "/music",
    label: "Music",
    shortLabel: "Music",
    description: "Songs, hymns and lyrics",
    icon: Music,
    shortcut: navShortcut("music", "Music", 2),
  },
  {
    id: "bible",
    group: "library",
    href: "/bible",
    label: "Bible",
    shortLabel: "Bible",
    description: "Offline reader and Scripture search",
    icon: BookOpen,
    shortcut: navShortcut("bible", "Bible", 3),
  },
  {
    id: "books",
    group: "library",
    href: "/books",
    label: "Books",
    shortLabel: "Books",
    description: "Authorized local library and passages",
    icon: Library,
    shortcut: navShortcut("books", "Books", 4),
  },
  {
    id: "presentation",
    group: "output",
    href: "/presentation",
    label: "Presentation",
    shortLabel: "Output",
    description: "OBS overlay, projector and program",
    icon: MonitorPlay,
    shortcut: navShortcut("presentation", "Presentation", 5),
  },
  {
    id: "settings",
    group: "system",
    href: "/settings",
    label: "Settings",
    shortLabel: "Settings",
    description: "Devices, appearance, privacy and sources",
    icon: Settings,
    shortcut: navShortcut("settings", "Settings", 6),
  },
  {
    id: "guide",
    group: "system",
    href: "/guide",
    label: "Guide",
    shortLabel: "Guide",
    description: "Step-by-step help for every feature",
    icon: CircleHelp,
    shortcut: navShortcut("guide", "Guide", 7),
    inCompactBar: false,
  },
] as const;

/** Items in the compact bottom tab bar (six fit comfortably from 320 px). */
export const COMPACT_NAV_ITEMS: readonly NavItem[] = NAV_ITEMS.filter((item) => item.inCompactBar !== false);

/** Resolve the active nav item for a pathname (static export may add a trailing slash). */
export function findActiveNavItem(pathname: string | null): NavItem | undefined {
  const normalized = (pathname ?? "/").replace(/\/+$/, "") || "/";
  return NAV_ITEMS.find((item) =>
    item.href === "/" ? normalized === "/" : normalized === item.href || normalized.startsWith(`${item.href}/`),
  );
}
