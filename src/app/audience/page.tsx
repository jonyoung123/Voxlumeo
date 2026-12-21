import type { Metadata } from "next";
import { AudienceView } from "@/features/presentation/views/AudienceView";

export const metadata: Metadata = { title: "Audience output", robots: { index: false } };

/**
 * Isolated audience window (Tauri label "audience"). Outside the
 * (workspace) group: no shell, no operator providers, no preferences.
 */
export default function AudiencePage() {
  return <AudienceView />;
}
