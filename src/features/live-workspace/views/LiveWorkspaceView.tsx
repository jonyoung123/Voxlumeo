"use client";

import { Inbox, Mic, MonitorPlay } from "lucide-react";
import { useRef, type CSSProperties, type ReactNode } from "react";
import { ResizeHandle } from "@/core/components/ResizeHandle";
import { WORKSPACE_LIMITS } from "@/features/settings/models/preferences";
import type { SideColumn } from "../models/columns";
import { useWorkspaceColumns } from "../viewmodels/useWorkspaceColumns";
import { PageHeader } from "@/core/components/PageHeader";
import { GuideLink } from "@/core/components/GuideLink";
import { TabList, tabId, tabPanelId, type TabItem } from "@/core/components/Tabs";
import { cn } from "@/core/utils/cn";
import { useLiveWorkspace, type LiveRegion } from "../viewmodels/useLiveWorkspace";
import { LiveInputRegion } from "./LiveInputRegion";
import { OutputRegion } from "./OutputRegion";
import { SuggestionsRegion } from "./SuggestionsRegion";
import { WelcomeCard } from "./WelcomeCard";

const TAB_PREFIX = "live";
const TABS: readonly TabItem<LiveRegion>[] = [
  { id: "input", label: "Input", icon: Mic },
  { id: "suggestions", label: "Suggestions", icon: Inbox },
  { id: "output", label: "Output", icon: MonitorPlay },
];

/**
 * Operator console. Desktop: input | suggestions | preview & program side by
 * side when there is room (stacked otherwise). Narrow: one region at a time behind tabs (regions stay mounted, so
 * switching never interrupts anything). Status stays in the app header.
 */
export function LiveWorkspaceView() {
  const { activeRegion, setActiveRegion, suggestionFilter, setSuggestionFilter, wide } = useLiveWorkspace();
  const gridRef = useRef<HTMLDivElement>(null);
  const columns = useWorkspaceColumns(gridRef);

  // Only shown when the regions sit side by side (same condition as the grid).
  const handle = (column: SideColumn, label: string) => (
    <ResizeHandle
      label={label}
      value={columns.width(column)}
      min={WORKSPACE_LIMITS[column].min}
      max={WORKSPACE_LIMITS[column].max}
      direction={column === "input" ? 1 : -1}
      onResize={(width) => columns.resize(column, width)}
      onCommit={columns.commit}
      onReset={() => columns.reset(column)}
      className="hidden wide:@min-[46rem]:flex"
    />
  );

  const region = (id: LiveRegion, children: ReactNode) => (
    <div
      {...(wide ? {} : { role: "tabpanel", id: tabPanelId(TAB_PREFIX, id), "aria-labelledby": tabId(TAB_PREFIX, id) })}
      className={cn("min-w-0 flex-col", activeRegion === id ? "flex" : "hidden wide:flex")}
    >
      {children}
    </div>
  );

  return (
    <div className="flex flex-1 flex-col">
      <WelcomeCard />
      <PageHeader
        title="Live Workspace"
        description="Review what Voxlumeo hears and decide what your audience sees."
        actions={<GuideLink href="/guide#live-workspace" />}
        className="mb-4"
      />

      <TabList
        label="Workspace regions"
        idPrefix={TAB_PREFIX}
        items={TABS}
        value={activeRegion}
        onChange={setActiveRegion}
        className="mb-4 wide:hidden"
      />

      {/* Columns follow the width actually available (container query), not the layout preference:
          with Desktop forced on a narrow window the regions stack instead of overflowing. */}
      {/* Side columns use the operator's dragged widths (rem) but may shrink to their minimum when the
          window is small (the minimums are also capped to a share of the width, so the columns always fit). */}
      <div
        ref={gridRef}
        style={
          {
            "--vx-input-w": `${columns.width("input")}rem`,
            "--vx-output-w": `${columns.width("output")}rem`,
          } as CSSProperties
        }
        className="grid flex-1 gap-4 wide:@min-[46rem]:grid-cols-[minmax(min(15rem,28%),var(--vx-input-w))_1rem_minmax(min(18rem,30%),1fr)_1rem_minmax(min(17rem,32%),var(--vx-output-w))] wide:@min-[46rem]:gap-x-0"
      >
        {region("input", <LiveInputRegion />)}
        {handle("input", "Resize Live input")}
        {region("suggestions", <SuggestionsRegion filter={suggestionFilter} onFilterChange={setSuggestionFilter} />)}
        {handle("output", "Resize Preview & program")}
        {region("output", <OutputRegion />)}
      </div>
    </div>
  );
}
