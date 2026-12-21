import type { CSSProperties } from "react";
import { cn } from "@/core/utils/cn";
import type { RenderPayload } from "../models/program";

export type StageBackdrop = "none" | "checker" | "camera";

const BACKDROPS: Record<StageBackdrop, string> = {
  none: "",
  checker: "vx-backdrop-checker",
  camera: "vx-backdrop-camera",
};

export interface StageRendererProps {
  payload: Pick<RenderPayload, "visible" | "lines" | "meta" | "style">;
  /** Operator previews only: what sits behind a transparent overlay. */
  backdrop?: StageBackdrop;
  /** Accessible name of the monitor, e.g. "Program: OBS overlay". */
  label?: string;
  className?: string;
  /** Fill the parent instead of keeping a 16:9 frame (projector window). */
  fill?: boolean;
}

/**
 * Renders the audience stage with the same markup and stylesheet
 * (src/styles/stage.css) as the OBS overlay page, so operator monitors and
 * the projector match the broadcast exactly. Text only, never HTML.
 */
export function StageRenderer({ payload, backdrop = "none", label, className, fill }: StageRendererProps) {
  const { style } = payload;
  const visible = payload.visible && payload.lines.length > 0;
  const vars = { "--vx-scale": String(style.fontScale), "--vx-margin": String(style.margin) } as CSSProperties;
  return (
    <div
      role={label ? "img" : undefined}
      aria-label={label ? `${label}: ${visible ? payload.lines.join(" ") : "blank"}` : undefined}
      className={cn("vx-stage-frame w-full", fill ? "h-full" : "aspect-video", BACKDROPS[backdrop], className)}
    >
      <div
        className="vx-stage"
        data-visible={visible ? "true" : "false"}
        data-layout={style.layout}
        data-align={style.align}
        data-plate={style.plate}
        style={vars}
      >
        {visible ? (
          <div className="vx-stage__box">
            <p className="vx-stage__text">
              {payload.lines.map((line, i) => (
                <span key={i} className="vx-stage__line">
                  {line}
                </span>
              ))}
            </p>
            {payload.meta ? <p className="vx-stage__meta">{payload.meta}</p> : null}
          </div>
        ) : null}
      </div>
    </div>
  );
}
