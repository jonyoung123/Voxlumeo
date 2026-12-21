import { Fragment } from "react";

export interface HighlightedTextProps {
  text: string;
  /** [start, end) ranges in UTF-16 code units (JS string indices). */
  ranges: readonly (readonly [number, number])[];
}

/** Text with matching evidence marked. Ranges come from the native matcher. */
export function HighlightedText({ text, ranges }: HighlightedTextProps) {
  const sorted = [...ranges]
    .filter(([s, e]) => s >= 0 && e <= text.length && e > s)
    .sort((a, b) => a[0] - b[0]);
  const parts: React.ReactNode[] = [];
  let cursor = 0;
  sorted.forEach(([start, end], i) => {
    if (start < cursor) return;
    parts.push(<Fragment key={`t${i}`}>{text.slice(cursor, start)}</Fragment>);
    parts.push(
      <mark key={`m${i}`} className="rounded-sm bg-discovery/60 px-0.5 text-fg">
        {text.slice(start, end)}
      </mark>,
    );
    cursor = end;
  });
  parts.push(<Fragment key="rest">{text.slice(cursor)}</Fragment>);
  return <>{parts}</>;
}
