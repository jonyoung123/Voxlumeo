import type { LayoutPreference, TextScalePreference, ThemePreference } from "./preferences";
import { SETTINGS_CATEGORIES, type SettingsCategoryId } from "./settingsCategories";

export interface SettingsSummaryInput {
  /** Undefined until the client knows the stored theme. */
  theme?: ThemePreference;
  layout: LayoutPreference;
  textScale: TextScalePreference;
  /** Bytes Voxlumeo stores in this window's local storage, or null if unknown. */
  storedBytes: number | null;
  shortcutCount: number;
  /** App version from the native side, if available. */
  version?: string;
  runtime: "desktop" | "browser" | null;
  /** Output status mirror (from the presentation store). */
  audio?: { state: string; device: string | null };
  /** Name of the installed speech model, null when none, undefined when unknown. */
  speechModel?: string | null;
  outputs?: { overlay: "stopped" | "starting" | "running" | "error"; projector: "closed" | "open" | "disconnected" };
}

export interface CategorySummary {
  summary: string;
  /** Short badge, e.g. "Phase 4" for categories not functional yet. */
  badge?: string;
}

const THEME_LABEL: Record<ThemePreference, string> = { system: "System theme", light: "Light", dark: "Dark" };
const LAYOUT_LABEL: Record<LayoutPreference, string> = { auto: "Auto layout", desktop: "Desktop layout", mobile: "Compact layout" };
const TEXT_LABEL: Record<TextScalePreference, string> = { default: "Default text", large: "Large text", larger: "Larger text" };

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/** One-line, honest summaries for the Settings category list. Pure for testing. */
export function summarizeSettings(input: SettingsSummaryInput): Record<SettingsCategoryId, CategorySummary> {
  const phase = (id: SettingsCategoryId) => {
    const planned = SETTINGS_CATEGORIES.find((category) => category.id === id)?.plannedPhase;
    return planned ? `Phase ${planned}` : undefined;
  };

  const appearance = [input.theme ? THEME_LABEL[input.theme] : null, LAYOUT_LABEL[input.layout], TEXT_LABEL[input.textScale]]
    .filter(Boolean)
    .join(" · ");

  const about =
    input.runtime === "browser"
      ? "Browser preview"
      : input.version
        ? `Version ${input.version}`
        : "Voxlumeo";

  return {
    appearance: { summary: appearance },
    audio: { summary: audioSummary(input), badge: phase("audio") },
    recognition: { summary: recognitionSummary(input), badge: phase("recognition") },
    presentation: { summary: outputsSummary(input), badge: phase("presentation") },
    content: {
      summary:
        input.storedBytes === null
          ? "Bundled Bible, hymns and books"
          : input.storedBytes === 0
            ? "Bundled libraries · defaults"
            : `Bundled libraries · ${formatBytes(input.storedBytes)} of settings`,
    },
    shortcuts: { summary: `${input.shortcutCount} shortcuts` },
    privacy: { summary: "No history · no telemetry" },
    about: { summary: about },
  };
}

function outputsSummary(input: SettingsSummaryInput): string {
  if (input.runtime === "browser") return "Needs the desktop app";
  const overlay = input.outputs?.overlay ?? "stopped";
  const projector = input.outputs?.projector ?? "closed";
  const overlayText = overlay === "running" ? "Overlay on" : overlay === "error" ? "Overlay problem" : "Overlay off";
  return `${overlayText} · projector ${projector === "open" ? "open" : "closed"}`;
}

function audioSummary(input: SettingsSummaryInput): string {
  if (input.runtime === "browser") return "Needs the desktop app";
  const state = input.audio?.state ?? "idle";
  if (state === "listening" || state === "paused") return `${state === "listening" ? "Listening" : "Paused"} · ${input.audio?.device ?? "input"}`;
  return input.audio?.device ? `Off · ${input.audio.device}` : "Off · system default input";
}

function recognitionSummary(input: SettingsSummaryInput): string {
  if (input.runtime === "browser") return "Needs the desktop app";
  if (input.speechModel === undefined) return "Local speech model";
  return input.speechModel ? `${input.speechModel} installed` : "No speech model installed";
}
