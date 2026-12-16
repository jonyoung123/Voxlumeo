import { cn } from "@/core/utils/cn";

export interface LevelMeterProps {
  label: string;
  /** 0–100. */
  value: number;
  valueText: string;
  bars?: number;
  className?: string;
}

/** Segmented input-level meter. Always paired with visible text by the caller. */
export function LevelMeter({ label, value, valueText, bars = 24, className }: LevelMeterProps) {
  const clamped = Math.max(0, Math.min(100, value));
  const lit = Math.round((clamped / 100) * bars);
  return (
    <div
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={clamped}
      aria-valuetext={valueText}
      className={cn("flex h-12 items-center gap-1 rounded-control bg-sunken px-3", className)}
    >
      {Array.from({ length: bars }, (_, i) => (
        <span
          key={i}
          aria-hidden
          className={cn("h-1 flex-1 rounded-full", i < lit ? "h-4 bg-accent" : "bg-line-strong")}
        />
      ))}
    </div>
  );
}
