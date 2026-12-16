import type { Metadata } from "next";
import { AudioLines, FileText, ListMusic, Search } from "lucide-react";
import { PlannedWorkspace } from "@/core/components/PlannedWorkspace";

export const metadata: Metadata = { title: "Music" };

export default function MusicPage() {
  return (
    <PlannedWorkspace
      guideHref="/guide#music"
      title="Music"
      description="Find songs and hymns, then present their lyrics line by line."
      capabilities={[
        { icon: ListMusic, title: "Local hymn & song library", description: "Public-domain hymns and your own authorized TXT, LRC or JSON lyrics, searchable offline." },
        { icon: Search, title: "Title, artist & phrase search", description: "Search by title, artist or a remembered lyric phrase, with manual selection when unsure." },
        { icon: FileText, title: "Synced & manual lyrics", description: "Timed lyrics only when a reliable offset exists; otherwise manual line and verse navigation." },
        { icon: AudioLines, title: "Recording recognition (optional)", description: "Experimental, opt-in fingerprinting for recorded music. Never used for live singing." },
      ]}
    />
  );
}
