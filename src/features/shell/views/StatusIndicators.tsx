"use client";

import { Mic, MicOff, MonitorUp, Tv } from "lucide-react";
import { Badge } from "@/core/components/Badge";
import { cn } from "@/core/utils/cn";
import { useShellStatus, type StatusItem } from "../viewmodels/useShellStatus";

export function statusIcon(item: StatusItem) {
  if (item.id === "microphone") return item.tone === "neutral" ? MicOff : Mic;
  if (item.id === "program") return Tv;
  return MonitorUp;
}

/** Persistent operator status. Always paired text + icon; colour is secondary. */
export function StatusIndicators({ className }: { className?: string }) {
  const items = useShellStatus();
  return (
    <ul aria-label="Session status" className={cn("flex min-w-0 items-center gap-1.5", className)}>
      {items.map((item) => (
        <li
          key={item.id}
          title={item.description}
          className={cn("min-w-0", item.id === "overlay" && "hidden sm:block")}
        >
          <span className="sr-only">{item.description}</span>
          <Badge tone={item.tone} icon={statusIcon(item)} dot={item.dot} className="normal-case tracking-normal">
            <span aria-hidden>{item.label}</span>
          </Badge>
        </li>
      ))}
    </ul>
  );
}
