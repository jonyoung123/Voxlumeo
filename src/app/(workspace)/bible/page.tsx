import type { Metadata } from "next";
import { BookOpen, Bookmark, Languages, Search } from "lucide-react";
import { PlannedWorkspace } from "@/core/components/PlannedWorkspace";

export const metadata: Metadata = { title: "Bible" };

export default function BiblePage() {
  return (
    <PlannedWorkspace
      guideHref="/guide#bible"
      title="Bible"
      description="Read and search Scripture offline — no microphone or model needed."
      capabilities={[
        { icon: BookOpen, title: "Full offline reader", description: "Book, chapter and verse navigation across book boundaries, with comfortable reading controls." },
        { icon: Search, title: "Reference & keyword search", description: "Type “John 3 16” or a remembered phrase and jump straight to the passage." },
        { icon: Languages, title: "Licensed editions", description: "Verified public-domain editions such as KJV, WEB and ASV, each with attribution." },
        { icon: Bookmark, title: "Bookmarks", description: "Save references you choose. Voxlumeo never records reading history." },
      ]}
    />
  );
}
