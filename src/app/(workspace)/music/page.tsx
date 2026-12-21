import type { Metadata } from "next";
import { MusicView } from "@/features/music/views/MusicView";

export const metadata: Metadata = { title: "Music" };

export default function MusicPage() {
  return <MusicView />;
}
