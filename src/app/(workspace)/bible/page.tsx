import type { Metadata } from "next";
import { BibleView } from "@/features/bible-reader/views/BibleView";

export const metadata: Metadata = { title: "Bible" };

export default function BiblePage() {
  return <BibleView />;
}
