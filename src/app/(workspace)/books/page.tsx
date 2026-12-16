import type { Metadata } from "next";
import { FileUp, Library, Search, TextQuote } from "lucide-react";
import { PlannedWorkspace } from "@/core/components/PlannedWorkspace";

export const metadata: Metadata = { title: "Books" };

export default function BooksPage() {
  return (
    <PlannedWorkspace
      guideHref="/guide#books"
      title="Books"
      description="Search and read passages from books you are authorized to use."
      capabilities={[
        { icon: Library, title: "Local library", description: "A starter set of verified public-domain books, stored and indexed on this device." },
        { icon: FileUp, title: "Authorized imports", description: "Import DRM-free TXT or EPUB files safely, with title, author, edition and rights notice." },
        { icon: Search, title: "Passage search", description: "Find exact and near-exact passages with chapter and paragraph position." },
        { icon: TextQuote, title: "Honest coverage", description: "Out-of-library quotes show a clear no-match state — passages are never invented." },
      ]}
    />
  );
}
