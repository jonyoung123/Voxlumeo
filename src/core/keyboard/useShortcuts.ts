"use client";

import { useEffect, useRef } from "react";
import { isEditableTarget, matchesChord, type ShortcutDefinition } from "./shortcuts";

export interface ShortcutBinding {
  definition: ShortcutDefinition;
  run: () => void;
}

/**
 * Register window-level shortcuts for the lifetime of the calling component.
 * Bindings are read through a ref so callers may pass a fresh array each render
 * without re-subscribing.
 */
export function useShortcuts(bindings: readonly ShortcutBinding[], enabled = true): void {
  const ref = useRef(bindings);
  useEffect(() => {
    ref.current = bindings;
  });

  useEffect(() => {
    if (!enabled) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.repeat || event.isComposing) return;
      if (isEditableTarget(event.target)) return;
      for (const binding of ref.current) {
        if (matchesChord(event, binding.definition.chord)) {
          event.preventDefault();
          binding.run();
          return;
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [enabled]);
}
