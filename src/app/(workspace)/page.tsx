import type { Metadata } from "next";
import { LiveWorkspaceView } from "@/features/live-workspace/views/LiveWorkspaceView";

export const metadata: Metadata = { title: "Live Workspace" };

export default function LiveWorkspacePage() {
  return <LiveWorkspaceView />;
}
