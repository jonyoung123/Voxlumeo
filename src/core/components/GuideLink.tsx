import Link from "next/link";
import { CircleHelp } from "lucide-react";

/** "How to use" link to a step-by-step guide. */
export function GuideLink({ href }: { href: string }) {
  return (
    <Link
      href={href}
      className="inline-flex min-h-10 items-center gap-2 rounded-button border border-line-strong bg-surface px-4 text-sm font-bold text-fg hover:bg-sunken"
    >
      <CircleHelp aria-hidden className="size-4 text-accent-fg" />
      How to use
    </Link>
  );
}
