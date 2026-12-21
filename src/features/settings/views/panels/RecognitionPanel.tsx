"use client";

import Link from "next/link";
import { Download, Trash2, X } from "lucide-react";
import { Badge } from "@/core/components/Badge";
import { Button } from "@/core/components/Button";
import { Notice } from "@/core/components/Notice";
import { SettingGroup, SettingRow } from "@/core/components/SettingRow";
import { Switch } from "@/core/components/Switch";
import { RecognitionFocusSelector } from "@/features/recognition/views/RecognitionFocusSelector";
import type { ModelInfo } from "@/features/recognition/models/recognition";
import { describeEngine } from "@/features/recognition/models/recognition";
import { modelActions, suggestionActions, useRecognition } from "@/features/recognition/viewmodels/recognitionStore";
import { formatBytes } from "../../models/settingsSummaries";
import { usePreferences } from "../../viewmodels/preferencesStore";
import { useProviders } from "@/features/music/viewmodels/useProviders";

const switchRow = "py-4 first:pt-0 last:pb-0";

function ModelRow({ model, desktop }: { model: ModelInfo; desktop: boolean }) {
  const busy = model.state === "downloading" || model.state === "verifying";
  const percent = model.sizeBytes ? Math.floor((model.receivedBytes / model.sizeBytes) * 100) : 0;
  return (
    <SettingRow
      label={model.name}
      description={
        <>
          {model.description} {formatBytes(model.sizeBytes)} from {model.source} · {model.license}. Downloaded only
          when you choose Download, then checked against its published checksum.
          {model.state === "failed" && model.message ? <span className="mt-1 block text-warning-fg">{model.message}</span> : null}
        </>
      }
      badge={
        model.state === "installed" ? (
          <Badge tone="discovery">Installed</Badge>
        ) : model.recommended ? (
          <Badge tone="accent">Recommended</Badge>
        ) : undefined
      }
      stacked={busy}
    >
      {busy ? (
        <div className="flex w-full items-center gap-3">
          <progress
            className="h-2 min-w-0 flex-1 accent-[var(--color-accent)]"
            max={100}
            value={percent}
            aria-label={`Downloading ${model.name}`}
            aria-valuetext={model.state === "verifying" ? "Verifying" : `${percent}%`}
          />
          <span className="w-28 shrink-0 text-xs tabular-nums text-fg-muted">
            {model.state === "verifying" ? "Verifying…" : `${formatBytes(model.receivedBytes)} · ${percent}%`}
          </span>
          {model.state === "downloading" ? (
            <Button size="sm" icon={X} onClick={() => void modelActions.cancel(model.id)}>
              Cancel
            </Button>
          ) : null}
        </div>
      ) : model.state === "installed" ? (
        <Button size="sm" icon={Trash2} disabled={!desktop} onClick={() => void modelActions.remove(model.id)}>
          Remove
        </Button>
      ) : (
        <Button size="sm" icon={Download} disabled={!desktop} onClick={() => void modelActions.install(model.id)}>
          {model.state === "failed" ? "Try again" : `Download ${formatBytes(model.sizeBytes)}`}
        </Button>
      )}
    </SettingRow>
  );
}

export function RecognitionPanel() {
  const { runtime, models, status } = useRecognition();
  const { preferences } = usePreferences();
  const desktop = runtime === "desktop";
  const engine = describeEngine(status);
  const paused = status?.suggestionsPaused ?? false;
  const providers = useProviders();
  const speechModels = models?.filter((m) => m.kind === "speech") ?? null;
  const classifierModels = models?.filter((m) => m.kind === "soundClassifier") ?? [];
  const classifierLabel = status?.classifier === "yamnet" ? "YAMNet" : "Built-in estimate";

  return (
    <div className="flex flex-col gap-5">
      {!desktop && runtime !== "unknown" ? <Notice>Recognition needs the Voxlumeo desktop app.</Notice> : null}

      <SettingGroup title="Speech model">
        {speechModels && speechModels.length > 0 ? (
          speechModels.map((model) => <ModelRow key={model.id} model={model} desktop={desktop} />)
        ) : (
          <SettingRow
            label="Local speech model"
            description="Speech is transcribed on this device with whisper.cpp. Models are offered here in the desktop app, with their size and source shown before anything is downloaded."
          />
        )}
        {desktop ? (
          <SettingRow
            label="Engine"
            description="Audio is transcribed on this computer; no audio or transcript leaves it."
            badge={<Badge tone={engine.tone}>{engine.label}</Badge>}
          />
        ) : null}
      </SettingGroup>

      <SettingGroup title="Sound classification">
        <SettingRow
          label="Speech, music or singing"
          description="While listening, Voxlumeo estimates what it hears to decide what to run first: speech is always transcribed; during instrumental music, transcription waits its turn. It never hides a suggestion and is never shown to the audience. The built-in estimate can't tell a choir from an organ, so it is labelled an estimate."
          badge={desktop ? <Badge>{classifierLabel}</Badge> : undefined}
        />
        {classifierModels.map((model) => (
          <ModelRow key={model.id} model={model} desktop={desktop} />
        ))}
        {status?.classifierMessage ? <Notice tone="warning">{status.classifierMessage}</Notice> : null}
        {classifierModels.length > 0 ? (
          <p className="text-xs text-fg-muted">A newly downloaded or removed classifier is used from the next time you start listening.</p>
        ) : null}
      </SettingGroup>

      <SettingGroup title="What to listen for">
        <SettingRow label="Recognition focus" description="Shared with Live Workspace; changes apply immediately, even mid-session." stacked>
          <RecognitionFocusSelector />
        </SettingRow>
        <SettingRow
          label="Scripture edition"
          description={
            <>
              Spoken quotations are matched against your reading edition ({preferences.reading.edition.toUpperCase()}). Quotes from
              another translation can still match when enough words agree. Change it in the{" "}
              <Link className="font-bold text-accent-fg underline" href="/bible">
                Bible reader
              </Link>
              .
            </>
          }
        />
      </SettingGroup>

      <SettingGroup title="Suggestions">
        <Switch
          className={switchRow}
          label="Pause new suggestions"
          description="Keeps listening and transcribing, but adds no new cards until you resume. Also available in Live Workspace."
          checked={paused}
          onChange={(next) => void suggestionActions.setPaused(next)}
          disabled={!desktop}
        />
        <SettingRow
          label="Only clear matches"
          description="Suggestions appear only for spoken references, exact or partial quotations, and close paraphrases of text in your libraries. Weak, word-overlap matches are never shown."
          badge={<Badge>Fixed</Badge>}
        />
        <SettingRow
          label="Repeat handling"
          description="A passage heard again updates its card. Dismissed suggestions stay quiet for 10 minutes, snoozed ones for 3; unreviewed suggestions expire after 3 minutes. All of it is cleared when you stop listening."
          badge={<Badge>Session only</Badge>}
        />
        {desktop && status?.lastLatencyMs != null ? (
          <SettingRow
            label="Speed"
            description={`Last speech window took ${status.lastLatencyMs} ms (${((status.realtimeFactor ?? 0) * 100).toFixed(0)}% of real time).${status.dropped ? ` ${status.dropped} windows were skipped because recognition fell behind.` : ""}`}
          />
        ) : null}
      </SettingGroup>

      <SettingGroup title="Online providers">
        <Switch
          className={switchRow}
          label="Look up lyrics online"
          description="Sends only the song title and artist you type to LRCLIB (lrclib.net). Never audio. Off by default."
          checked={providers.consent?.lyricsOnline ?? false}
          onChange={(next) => void providers.setConsent({ lyricsOnline: next })}
          disabled={!desktop || providers.consent === null}
        />
        <Switch
          className={switchRow}
          label="Identify recorded music online (experimental)"
          description={
            providers.songrec?.installed
              ? `When you choose Identify, a fingerprint of the last 10 seconds is sent to Shazam through SongRec (${providers.songrec.location}). Off by default.`
              : "Needs SongRec, an unofficial open-source Shazam client you install yourself (macOS support is unofficial). Not installed."
          }
          checked={providers.consent?.musicFingerprint ?? false}
          onChange={(next) => void providers.setConsent({ musicFingerprint: next })}
          disabled={!desktop || providers.consent === null || !providers.songrec?.installed}
        />
        <Switch
          className={switchRow}
          label="Identify automatically when music plays"
          description="Needs the switch above. After about 8 seconds of music, the last 10 seconds are fingerprinted once; then it checks again every minute while music continues (30 s to 2 minutes after misses, at most 40 an hour). Choose “Wrong song” to try again from the next lines. Only while listening with Music in focus. Results only appear as suggestions."
          checked={(providers.consent?.musicFingerprint ?? false) && (providers.consent?.autoIdentify ?? false)}
          onChange={(next) => void providers.setConsent({ autoIdentify: next })}
          disabled={!desktop || !providers.consent?.musicFingerprint || !providers.songrec?.installed}
        />
        {providers.error ? <Notice tone="warning">{providers.error}</Notice> : null}
      </SettingGroup>
    </div>
  );
}
