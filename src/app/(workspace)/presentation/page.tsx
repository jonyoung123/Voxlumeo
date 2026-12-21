import type { Metadata } from "next";
import { PresentationView } from "@/features/presentation/views/PresentationView";

export const metadata: Metadata = { title: "Presentation" };

export default function PresentationPage() {
  return <PresentationView />;
}
