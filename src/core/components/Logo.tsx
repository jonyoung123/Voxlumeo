import Image from "next/image";
import { cn } from "@/core/utils/cn";
import { APP_NAME } from "@/core/config/app";

/**
 * Official Voxlumeo marks (public/brand, copied unmodified from docs/brand/assets).
 * Primary artwork on light surfaces, reverse artwork on dark — swapped with CSS
 * so the correct mark is painted before hydration. Respect brand minimum sizes:
 * lockup ≥ 120px wide, symbol ≥ 24px.
 */
export function LogoLockup({ width = 140, className }: { width?: number; className?: string }) {
  const w = Math.max(120, width);
  const h = Math.round(w / 4); // supplied artwork is 400×100
  return (
    <span className={cn("inline-flex shrink-0", className)} style={{ width: w, height: h }}>
      <Image src="/brand/logo-primary.svg" alt={APP_NAME} width={w} height={h} className="dark:hidden" loading="eager" />
      <Image
        src="/brand/logo-reverse.svg"
        alt={APP_NAME}
        width={w}
        height={h}
        className="hidden dark:block"
        loading="eager"
      />
    </span>
  );
}

export interface LogoSymbolProps {
  size?: number;
  className?: string;
  decorative?: boolean;
  /** `auto` follows the theme; `reverse` is for always-dark (stage) surfaces. */
  variant?: "auto" | "primary" | "reverse";
}

export function LogoSymbol({ size = 32, className, decorative = false, variant = "auto" }: LogoSymbolProps) {
  const s = Math.max(24, size);
  const alt = decorative ? "" : APP_NAME;
  return (
    <span className={cn("inline-flex shrink-0", className)} style={{ width: s, height: s }}>
      {variant !== "reverse" ? (
        <Image
          src="/brand/symbol-primary.svg"
          alt={alt}
          width={s}
          height={s}
          loading="eager"
          className={variant === "auto" ? "dark:hidden" : undefined}
        />
      ) : null}
      {variant !== "primary" ? (
        <Image
          src="/brand/symbol-reverse.svg"
          alt={alt}
          width={s}
          height={s}
          loading="eager"
          className={variant === "auto" ? "hidden dark:block" : undefined}
        />
      ) : null}
    </span>
  );
}
