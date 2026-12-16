import type { Metadata } from "next";
import { Eye, Keyboard, MonitorUp, Projector } from "lucide-react";
import { PlannedWorkspace } from "@/core/components/PlannedWorkspace";

export const metadata: Metadata = { title: "Presentation" };

export default function PresentationPage() {
  return (
    <PlannedWorkspace
      guideHref="/guide#obs-overlay"
      title="Presentation"
      description="Control what your audience sees on stream and on screen."
      capabilities={[
        { icon: MonitorUp, title: "OBS Browser Source overlay", description: "A transparent, local-only overlay URL that composites approved lyrics, verses or passages above your camera." },
        { icon: Eye, title: "Preview & program", description: "Prepare privately, then take live explicitly. Lock, blank and restore at any time." },
        { icon: Projector, title: "Projector window (optional)", description: "A separate audience window on a chosen display that never shows operator controls." },
        { icon: Keyboard, title: "Operator shortcuts", description: "Unambiguous keys for next/previous line or verse, take live and blank." },
      ]}
    />
  );
}
