"use client";

import { Inbox, Mic, MonitorPlay } from "lucide-react";
import type { ReactNode } from "react";
import { PageHeader } from "@/core/components/PageHeader";
import { GuideLink } from "@/core/components/PlannedWorkspace";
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
      <div className="grid flex-1 gap-4 wide:@min-[46rem]:grid-cols-[minmax(17rem,21rem)_minmax(0,1fr)_minmax(18rem,24rem)]">
        {region("input", <LiveInputRegion />)}
        {region("suggestions", <SuggestionsRegion filter={suggestionFilter} onFilterChange={setSuggestionFilter} />)}
        {region("output", <OutputRegion />)}
      </div>
    </div>
  );
}
