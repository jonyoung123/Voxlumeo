"use client";

import { useRouter } from "next/navigation";
import { useMemo } from "react";
import { NAV_ITEMS } from "@/core/config/navigation";
import { useShortcuts } from "@/core/keyboard/useShortcuts";

/** Alt/Option + 1…7 switches workspace. Navigation never affects audio or output. */
export function useNavigationShortcuts(): void {
  const router = useRouter();
  const bindings = useMemo(
    () => NAV_ITEMS.map((item) => ({ definition: item.shortcut, run: () => router.push(item.href) })),
    [router],
  );
  useShortcuts(bindings);
}
