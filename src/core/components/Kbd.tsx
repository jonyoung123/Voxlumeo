import { cn } from "@/core/utils/cn";

export function Kbd({ keys, className }: { keys: string[]; className?: string }) {
  return (
    <span className={cn("inline-flex items-center gap-1", className)}>
      {keys.map((key) => (
        <kbd
          key={key}
          className="min-w-6 rounded-md border border-line-strong bg-sunken px-1.5 py-0.5 text-center font-sans text-xs font-bold text-fg"
        >
          {key}
        </kbd>
      ))}
    </span>
  );
}
