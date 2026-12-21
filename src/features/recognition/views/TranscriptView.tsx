"use client";

import { useRecognition } from "../viewmodels/recognitionStore";

/** Rolling, in-memory transcript. Never saved; cleared when listening stops. */
export function TranscriptView() {
  const { transcript, status, runtime } = useRecognition();
  const empty = transcript.segments.length === 0 && !transcript.partial;
  const placeholder =
    runtime !== "desktop"
      ? "Transcription runs in the Voxlumeo desktop app."
      : status?.engine === "noModel"
        ? "No speech model is installed, so nothing is transcribed. Download one in Settings › Recognition."
        : transcript.sessionId
          ? "Listening… words appear here as they are recognised."
          : "Start listening to see a live transcript. It stays in memory only and is cleared when you stop.";

  return (
    <section aria-labelledby="transcript-heading" className="flex min-h-32 flex-1 flex-col">
      <h3 id="transcript-heading" className="text-sm font-bold text-fg">
        Transcript
      </h3>
      {empty ? (
        <div className="mt-2 flex flex-1 items-center justify-center rounded-control border border-dashed border-line-strong p-4 text-center text-sm text-fg-muted">
          {placeholder}
        </div>
      ) : (
        <div
          role="log"
          aria-label="Live transcript"
          className="mt-2 flex max-h-64 flex-1 flex-col-reverse overflow-y-auto rounded-control bg-sunken p-3 text-sm"
        >
          {/* column-reverse keeps the newest line in view without scripted scrolling */}
          <div className="flex flex-col gap-1.5">
            {transcript.segments.map((s) => (
              <p key={s.id} className="text-fg">
                {s.text}
              </p>
            ))}
            {transcript.partial ? (
              <p className="italic text-fg-muted">
                <span className="sr-only">Still listening: </span>
                {transcript.partial}
              </p>
            ) : null}
          </div>
        </div>
      )}
    </section>
  );
}
