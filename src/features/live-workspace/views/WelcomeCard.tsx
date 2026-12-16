"use client";

import Link from "next/link";
import { ArrowRight, X } from "lucide-react";
import { IconButton } from "@/core/components/Button";
import { LogoSymbol } from "@/core/components/Logo";
import { APP_TAGLINE } from "@/core/config/app";
import { NAV_ITEMS } from "@/core/config/navigation";
import { useOnboarding } from "@/features/settings/viewmodels/useOnboarding";

const SHORTCUT_IDS = ["music", "bible", "books"] as const;

/** First-run orientation. Dismissal is the only thing stored. */
export function WelcomeCard() {
  const { showWelcome, dismiss } = useOnboarding();
  if (!showWelcome) return null;

  const shortcuts = NAV_ITEMS.filter((item) => (SHORTCUT_IDS as readonly string[]).includes(item.id));

  return (
    <section
      aria-labelledby="welcome-heading"
      className="relative mb-4 overflow-hidden rounded-card bg-stage p-5 text-on-stage wide:p-6"
    >
      <IconButton
        icon={X}
        label="Dismiss welcome"
        onClick={dismiss}
        className="absolute right-3 top-3 text-on-stage hover:bg-white/10"
      />
      <div className="flex items-center gap-3 pr-10">
        <LogoSymbol size={32} decorative variant="reverse" />
        <h2 id="welcome-heading" className="text-xl font-extrabold tracking-tight">
          {APP_TAGLINE}
        </h2>
      </div>
      <p className="mt-2 max-w-prose text-on-stage-muted">
        Listen live and review suggested songs, Scripture and book passages — or use each tool on its own. You decide
        what your audience sees. The microphone is used only when you start listening, and nothing you hear is saved.
      </p>
      <ul className="mt-4 grid grid-cols-1 gap-2 sm:grid-cols-3">
        {shortcuts.map((item) => {
          const Icon = item.icon;
          return (
            <li key={item.id} className="min-w-0">
              <Link
                href={item.href}
                className="group flex min-h-14 items-center gap-3 rounded-button bg-white/8 px-4 py-3 transition-colors hover:bg-white/14"
              >
                <Icon aria-hidden className="size-5 shrink-0 text-stage-accent" />
                <span className="min-w-0 flex-1">
                  <span className="block font-bold">{item.label}</span>
                  <span className="block truncate text-xs text-on-stage-muted">{item.description}</span>
                </span>
                <ArrowRight aria-hidden className="size-4 shrink-0 opacity-70 group-hover:opacity-100" />
              </Link>
            </li>
          );
        })}
      </ul>
      <Link
        href="/guide#getting-started"
        className="mt-4 inline-flex items-center gap-1.5 rounded-control text-sm font-bold text-stage-accent underline-offset-4 hover:underline"
      >
        New here? Follow the step-by-step guide
        <ArrowRight aria-hidden className="size-4" />
      </Link>
    </section>
  );
}
