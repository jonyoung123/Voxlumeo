import {
  AudioLines,
  Database,
  Info,
  Keyboard,
  MonitorPlay,
  Palette,
  ScanSearch,
  ShieldCheck,
  type LucideIcon,
} from "lucide-react";
import { readHashValue } from "@/core/utils/hash";

export const SETTINGS_CATEGORY_IDS = [
  "appearance",
  "audio",
  "recognition",
  "presentation",
  "content",
  "shortcuts",
  "privacy",
  "about",
] as const;

export type SettingsCategoryId = (typeof SETTINGS_CATEGORY_IDS)[number];

export const DEFAULT_SETTINGS_CATEGORY: SettingsCategoryId = "appearance";

export interface SettingsCategory {
  id: SettingsCategoryId;
  label: string;
  description: string;
  icon: LucideIcon;
  /** Implementation phase (docs/architecture/implementation-plan.md) when the category is not yet functional. */
  plannedPhase?: number;
}

export const SETTINGS_CATEGORIES: readonly SettingsCategory[] = [
  {
    id: "appearance",
    label: "Appearance",
    description: "Theme, layout, text size and motion for this operator window. Audience and overlay styling live in Presentation.",
    icon: Palette,
  },
  {
    id: "audio",
    label: "Audio input",
    description: "Input device, level calibration and listening behaviour.",
    icon: AudioLines,
    plannedPhase: 4,
  },
  {
    id: "recognition",
    label: "Recognition",
    description: "Speech model, default focus, suggestion sensitivity and online providers.",
    icon: ScanSearch,
    plannedPhase: 5,
  },
  {
    id: "presentation",
    label: "Presentation",
    description: "OBS Browser Source overlay, projector window and output styles.",
    icon: MonitorPlay,
    plannedPhase: 3,
  },
  {
    id: "content",
    label: "Content & storage",
    description: "What Voxlumeo keeps on this device: preferences, libraries and models.",
    icon: Database,
  },
  {
    id: "shortcuts",
    label: "Keyboard shortcuts",
    description: "Shortcuts are ignored while you are typing in a field.",
    icon: Keyboard,
  },
  {
    id: "privacy",
    label: "Privacy",
    description: "How Voxlumeo treats audio, transcripts and your data.",
    icon: ShieldCheck,
  },
  {
    id: "about",
    label: "About",
    description: "Version, platform, brand and acknowledgements.",
    icon: Info,
  },
];

export function isSettingsCategoryId(value: string): value is SettingsCategoryId {
  return (SETTINGS_CATEGORY_IDS as readonly string[]).includes(value);
}

/** Parse a location hash ("#privacy") into a category, ignoring anything unknown. */
export function parseSettingsHash(hash: string): SettingsCategoryId | null {
  const value = readHashValue(hash);
  return isSettingsCategoryId(value) ? value : null;
}

export function getSettingsCategory(id: SettingsCategoryId): SettingsCategory {
  return SETTINGS_CATEGORIES.find((category) => category.id === id)!;
}
