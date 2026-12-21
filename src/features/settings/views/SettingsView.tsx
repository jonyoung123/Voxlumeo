"use client";

import { MasterDetail, type MasterDetailItem } from "@/core/components/MasterDetail";
import { PageHeader } from "@/core/components/PageHeader";
import {
  DEFAULT_SETTINGS_CATEGORY,
  SETTINGS_CATEGORIES,
  getSettingsCategory,
  type SettingsCategoryId,
} from "../models/settingsCategories";
import { useSettingsCategory } from "../viewmodels/useSettingsCategory";
import { useSettingsOverview } from "../viewmodels/useSettingsOverview";
import { AppearancePanel } from "./panels/AppearancePanel";
import { AboutPanel, ContentPanel, PrivacyPanel, ShortcutsPanel } from "./panels/InfoPanels";
import { RecognitionPanel } from "./panels/RecognitionPanel";
import { AudioPanel } from "./panels/AudioPanel";
import { PresentationPanel } from "./panels/PresentationPanel";
import { SettingsPanel } from "./SettingsPanel";

/**
 * Two-pane Settings. Wide container: category list beside one panel.
 * Narrow container: list → panel with a back link. The selected category
 * is in the URL hash so it deep-links and Back works.
 */
export function SettingsView() {
  const { selected, select } = useSettingsCategory();
  const overview = useSettingsOverview();

  const items: MasterDetailItem<SettingsCategoryId>[] = SETTINGS_CATEGORIES.map(({ id, label, icon }) => {
    const { summary, badge } = overview.summaries[id];
    return { id, label, icon, summary, badge: badge ? { label: badge } : undefined };
  });

  return (
    <div className="flex flex-col gap-5">
      <PageHeader title="Settings" description="Devices, appearance, privacy and content sources." />
      <MasterDetail
        listLabel="Settings categories"
        backLabel="All settings"
        items={items}
        selected={selected}
        fallback={DEFAULT_SETTINGS_CATEGORY}
        onSelect={select}
      >
        {(active, headingRef) => (
          <SettingsPanel ref={headingRef} category={getSettingsCategory(active)} key={active}>
            {active === "appearance" ? <AppearancePanel /> : null}
            {active === "audio" ? <AudioPanel /> : null}
            {active === "recognition" ? <RecognitionPanel /> : null}
            {active === "presentation" ? <PresentationPanel /> : null}
            {active === "content" ? <ContentPanel storedBytes={overview.storedBytes} /> : null}
            {active === "shortcuts" ? <ShortcutsPanel /> : null}
            {active === "privacy" ? <PrivacyPanel /> : null}
            {active === "about" ? <AboutPanel runtime={overview.runtime} about={overview.about} /> : null}
          </SettingsPanel>
        )}
      </MasterDetail>
    </div>
  );
}
