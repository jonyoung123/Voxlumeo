"use client";

import {
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronUp,
  Eraser,
  Eye,
  EyeOff,
  Lock,
  LockOpen,
  Send,
  X,
} from "lucide-react";
import { Disclosure } from "@/core/components/Disclosure";
import { createStore, useStore } from "@/core/utils/createStore";
import { Badge } from "@/core/components/Badge";
import { Button, IconButton } from "@/core/components/Button";
import { Kbd } from "@/core/components/Kbd";
import { formatChord } from "@/core/keyboard/shortcuts";
import { useIsMac } from "@/core/keyboard/useIsMac";
import { cn } from "@/core/utils/cn";
import { baseRef, renderFor, sameRef, type PresentableContent } from "../models/program";
import { OUTPUT_SHORTCUTS } from "../models/shortcuts";
import { FollowAlongControls } from "./FollowAlongControls";
import { FollowControls } from "./FollowControls";
import {
  clearPreview,
  clearProgram,
  navigateProgram,
  selectPreviewBlock,
  stepPreview,
  takePreviewLive,
  toggleBlank,
  toggleLock,
  useOutputs,
  usePreview,
} from "../viewmodels/presentationStore";
import { StageRenderer, type StageBackdrop } from "./StageRenderer";
import { ReferenceEditor, WordingEditor } from "./PreviewEditors";

/** Which preview boxes are open. Kept while the app runs (not saved), so they stay as the operator left them for each new item. */
export const previewBoxesStore = createStore({ passage: true, wording: false });

/** Can Next/Previous go beyond this block? Scripture continues verse by verse through its chapter. */
export function canStep(content: PresentableContent | null, blockIndex: number, direction: 1 | -1): boolean {
  if (!content) return false;
  const inside = direction === 1 ? blockIndex < content.blocks.length - 1 : blockIndex > 0;
  if (inside) return true;
  const base = baseRef(content.contentRef);
  if (base.kind !== "scripture") return false;
  return direction === 1 || base.verseStart > 1;
}

function Hint({ shortcut }: { shortcut: keyof typeof OUTPUT_SHORTCUTS }) {
  const mac = useIsMac();
  return <Kbd keys={formatChord(OUTPUT_SHORTCUTS[shortcut].chord, mac)} className="hidden wide:inline-flex" />;
}

function BlockList({
  blocks,
  active,
  onSelect,
  label,
  live,
}: {
  blocks: readonly { label: string; lines: string[] }[];
  active: number;
  onSelect: (index: number) => void;
  label: string;
  live?: boolean;
}) {
  return (
    <ol aria-label={label} className="flex max-h-56 flex-col gap-1 overflow-y-auto pr-1">
      {blocks.map((block, i) => (
        <li key={i}>
          <button
            type="button"
            aria-current={i === active ? "step" : undefined}
            onClick={() => onSelect(i)}
            className={cn(
              "flex w-full gap-2 rounded-control border px-2.5 py-1.5 text-left text-sm",
              i === active
                ? live
                  ? "border-live bg-live-soft"
                  : "border-accent bg-accent-soft"
                : "border-transparent hover:bg-sunken",
            )}
          >
            <span className="w-16 shrink-0 text-xs font-bold text-fg-muted">{block.label}</span>
            <span className="line-clamp-2 text-fg">{block.lines.join(" / ")}</span>
          </button>
        </li>
      ))}
    </ol>
  );
}

export interface MonitorProps {
  backdrop?: StageBackdrop;
  /** Show the block list (full Presentation page) or just the monitor. */
  showBlocks?: boolean;
}

/** Private preview. Nothing here reaches an output until Take live. */
export function PreviewMonitor({ backdrop = "checker", showBlocks = true }: MonitorProps) {
  const { content, blockIndex, loading } = usePreview();
  const { program, runtime, busy } = useOutputs();
  const style = program?.overlayStyle;
  const locked = program?.locked ?? false;
  const alreadyLive = Boolean(content && program?.content && sameRef(content.contentRef, program.content.contentRef));
  const desktop = runtime === "desktop";
  const boxes = useStore(previewBoxesStore);
  const setBox = (box: "passage" | "wording", open: boolean) => previewBoxesStore.setState((s) => ({ ...s, [box]: open }));
  const contentKey = content ? JSON.stringify(content.contentRef) : "";
  const base = content ? baseRef(content.contentRef) : null;
  const edited = content?.contentRef.kind === "edited";

  return (
    <section aria-labelledby="preview-heading" className="flex flex-col gap-3 rounded-card border border-line bg-surface p-3 shadow-card">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 id="preview-heading" className="text-sm font-bold text-fg">
          Preview
        </h2>
        <div className="flex items-center gap-2">
          {alreadyLive ? <Badge tone="live">Also live</Badge> : null}
          <Badge tone="accent" icon={Eye}>
            Private
          </Badge>
        </div>
      </div>
      {content && style ? (
        <>
          <div>
            <p className="truncate font-bold text-fg">{content.title}</p>
            {content.subtitle ? <p className="truncate text-xs text-fg-muted">{content.subtitle}</p> : null}
            {content.notice ? <p className="text-xs text-fg-muted">{content.notice}</p> : null}
          </div>

          <StageRenderer
            payload={renderFor(content, blockIndex, true, style)}
            backdrop={backdrop}
            label="Preview monitor"
            className="rounded-control border border-line"
          />
          {base?.kind === "scripture" ? (
            <Disclosure title="Change passage" summary={content.title} open={boxes.passage} onToggle={(open) => setBox("passage", open)}>
              <ReferenceEditor key={JSON.stringify(base)} reference={base} disabled={!desktop || loading} />
            </Disclosure>
          ) : null}
          <Disclosure
            title="Edit wording"
            summary={edited ? "Edited by you" : undefined}
            open={boxes.wording}
            onToggle={(open) => setBox("wording", open)}
          >
            <WordingEditor
              key={contentKey}
              content={content}
              blockIndex={blockIndex}
              disabled={!desktop || loading}
              onDone={() => setBox("wording", false)}
            />
          </Disclosure>
          {showBlocks ? (
            <BlockList blocks={content.blocks} active={blockIndex} onSelect={selectPreviewBlock} label="Preview blocks" />
          ) : null}
          <div className="flex flex-wrap items-center gap-2">
            <Button
              variant="live"
              icon={Send}
              disabled={!desktop || busy || locked}
              title={locked ? "Output is locked. Unlock it to take new content." : "Show this block to your audience"}
              onClick={() => void takePreviewLive()}
              trailing={<Hint shortcut="takeLive" />}
              className="flex-1"
            >
              Take live
            </Button>
            <IconButton icon={ChevronUp} label="Previous preview block" disabled={blockIndex === 0} onClick={() => stepPreview(-1)} />
            <IconButton
              icon={ChevronDown}
              label="Next preview block"
              disabled={blockIndex >= content.blocks.length - 1}
              onClick={() => stepPreview(1)}
            />
            <IconButton icon={X} label="Clear preview" variant="ghost" onClick={clearPreview} />
          </div>
          {edited ? (
            <p className="text-xs font-bold text-accent-fg">Wording edited by you. The audience sees your version.</p>
          ) : null}
          {locked ? <p className="text-xs text-warning-fg">Output is locked: unlock it to take new content.</p> : null}
        </>
      ) : (
        <p className="py-6 text-center text-sm text-fg-muted" role="status">
          {loading ? "Preparing preview…" : "Nothing in preview. Choose Preview on a verse, song or passage, or a queued item."}
        </p>
      )}
    </section>
  );
}

/** What the audience sees now, with the program controls. */
export function ProgramMonitor({ backdrop = "camera", showBlocks = true }: MonitorProps) {
  const { program, runtime, busy } = useOutputs();
  const desktop = runtime === "desktop";
  const content = program?.content ?? null;
  const onAir = Boolean(program?.visible && content);
  const locked = program?.locked ?? false;
  const block = content?.blocks[program?.blockIndex ?? 0];

  return (
    <section
      aria-labelledby="program-heading"
      className={cn(
        "flex flex-col gap-3 rounded-card border-2 bg-surface p-3 shadow-card",
        onAir ? "border-live" : "border-line-strong",
      )}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 id="program-heading" className="text-sm font-bold text-fg">
          Program
        </h2>
        <div className="flex items-center gap-2">
          {locked ? (
            <Badge tone="warning" icon={Lock}>
              Locked
            </Badge>
          ) : null}
          {onAir ? (
            <Badge tone="live" dot>
              On air
            </Badge>
          ) : (
            <Badge icon={EyeOff}>{content ? "Blanked" : "Blank"}</Badge>
          )}
        </div>
      </div>
      {content ? (
        <div>
          <p className="truncate font-bold text-fg">{content.title}</p>
          <p className="truncate text-xs text-fg-muted">
            {block?.label} · {(program?.blockIndex ?? 0) + 1} of {content.blocks.length}
          </p>
        </div>
      ) : null}
      {content ? <FollowAlongControls content={content} disabled={!desktop} /> : null}
      {content ? <FollowControls content={content} disabled={!desktop || !program?.visible} /> : null}
      {program ? (
        <StageRenderer
          payload={renderFor(content, program.blockIndex, program.visible, program.overlayStyle)}
          backdrop={backdrop}
          label="Program monitor, OBS overlay"
          className="rounded-control border border-line"
        />
      ) : (
        <p className="py-6 text-center text-sm text-fg-muted">
          {runtime === "browser" ? "Outputs need the Voxlumeo desktop app." : "Connecting to outputs…"}
        </p>
      )}
      {!content && program ? <p className="text-center text-sm text-fg-muted">The audience sees nothing.</p> : null}
      {content && showBlocks ? (
        <BlockList
          blocks={content.blocks}
          active={program?.blockIndex ?? 0}
          onSelect={(index) => void navigateProgram({ direction: "to", index })}
          label="Live blocks (selecting one changes the output)"
          live
        />
      ) : null}
      <div className="flex flex-wrap items-center gap-2">
        <Button
          icon={ChevronLeft}
          disabled={!desktop || busy || !canStep(content, program?.blockIndex ?? 0, -1)}
          onClick={() => void navigateProgram({ direction: "previous" })}
          trailing={<Hint shortcut="programPrevious" />}
        >
          Previous
        </Button>
        <Button
          icon={ChevronRight}
          disabled={!desktop || busy || !canStep(content, program?.blockIndex ?? 0, 1)}
          onClick={() => void navigateProgram({ direction: "next" })}
          trailing={<Hint shortcut="programNext" />}
        >
          Next
        </Button>
        <Button
          icon={onAir ? EyeOff : Eye}
          disabled={!desktop || busy || !content}
          aria-pressed={!onAir && Boolean(content)}
          onClick={() => void toggleBlank()}
          trailing={<Hint shortcut="blank" />}
        >
          {onAir || !content ? "Blank" : "Restore"}
        </Button>
        <Button
          icon={locked ? LockOpen : Lock}
          disabled={!desktop || busy}
          aria-pressed={locked}
          onClick={() => void toggleLock()}
          trailing={<Hint shortcut="lock" />}
        >
          {locked ? "Unlock" : "Lock"}
        </Button>
        <IconButton
          icon={Eraser}
          label={locked ? "Clear output (unlock first)" : "Clear output"}
          variant="ghost"
          disabled={!desktop || busy || !content || locked}
          onClick={() => void clearProgram()}
        />
      </div>
    </section>
  );
}
