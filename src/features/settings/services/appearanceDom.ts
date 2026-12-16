import {
  LAYOUT_OPTIONS,
  MOTION_OPTIONS,
  PREFERENCES_MAX_BYTES,
  PREFERENCES_STORAGE_KEY,
  TEXT_SCALE_OPTIONS,
  type AppearancePreferences,
} from "../models/preferences";

/** Reflect appearance preferences as data attributes consumed by globals.css. */
export function applyAppearanceToDocument(
  appearance: AppearancePreferences,
  root: HTMLElement = document.documentElement,
): void {
  root.dataset.layout = appearance.layout;
  root.dataset.textScale = appearance.textScale;
  root.dataset.motion = appearance.motion;
}

/**
 * Inline script that applies stored appearance attributes before first paint
 * (prevents a desktop→mobile layout flash). It only accepts whitelisted values
 * and never throws. Generated from the same option lists as the Zod schema.
 */
export function buildAppearanceBootScript(): string {
  const allowed = {
    layout: LAYOUT_OPTIONS,
    textScale: TEXT_SCALE_OPTIONS,
    motion: MOTION_OPTIONS,
  };
  return `(function(){try{var r=localStorage.getItem(${JSON.stringify(PREFERENCES_STORAGE_KEY)});if(!r||r.length>${PREFERENCES_MAX_BYTES})return;var a=(JSON.parse(r)||{}).appearance||{};var o=${JSON.stringify(allowed)};var d=document.documentElement.dataset;for(var k in o){if(o[k].indexOf(a[k])>=0)d[k]=a[k];}}catch(e){}})();`;
}
