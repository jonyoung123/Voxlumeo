import { AppShell } from "@/features/shell/views/AppShell";
import { AppProviders } from "../providers";

/** Operator workspace frame: one persistent shell across all workspaces. */
export default function WorkspaceLayout({ children }: LayoutProps<"/">) {
  return (
    <AppProviders>
      <AppShell>{children}</AppShell>
    </AppProviders>
  );
}
