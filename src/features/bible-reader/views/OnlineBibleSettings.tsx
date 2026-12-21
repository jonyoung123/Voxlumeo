"use client";

import { useId, useState } from "react";
import { ExternalLink, KeyRound, RefreshCw, Trash2 } from "lucide-react";
import Link from "next/link";
import { Badge } from "@/core/components/Badge";
import { Button } from "@/core/components/Button";
import { Notice } from "@/core/components/Notice";
import { SettingGroup, SettingRow } from "@/core/components/SettingRow";
import { Switch } from "@/core/components/Switch";
import { API_BIBLE_FREE_CALLS_PER_MONTH } from "../models/onlineBible";
import { useOnlineBible } from "../viewmodels/useOnlineBible";

const switchRow = "py-4 first:pt-0 last:pb-0";

/**
 * Optional licensed Bible versions from API.Bible (ADR-0009). Off by
 * default; the user's own key stays in the system keychain.
 */
export function OnlineBibleSettings() {
  const online = useOnlineBible();
  const keyId = useId();
  const [key, setKey] = useState("");

  return (
    <SettingGroup title="Online Bible versions (API.Bible)">
      <Switch
        className={switchRow}
        label="Show licensed versions from API.Bible"
        description="For translations that can't be bundled, such as NLT or AMP. Needs your own free API.Bible key. When a chapter is shown, Voxlumeo sends only the version and chapter (for example “John 3”) plus the usage report API.Bible requires (an anonymous id made fresh each launch). Never audio, transcripts or searches. Off by default."
        checked={online.enabled}
        onChange={(next) => void online.setEnabled(next)}
        disabled={!online.desktop || !online.consentLoaded}
      />
      {!online.desktop ? (
        <p className="text-sm text-fg-muted">Available in the Voxlumeo desktop app.</p>
      ) : online.enabled ? (
        online.keySaved ? (
          <>
            <SettingRow
              label="Your API.Bible key"
              description="Saved in the system keychain, not in Voxlumeo's files."
              badge={<Badge tone="discovery">Saved</Badge>}
            >
              <Button size="sm" variant="ghost" icon={Trash2} disabled={online.busy} onClick={() => void online.removeKey()}>
                Remove key
              </Button>
            </SettingRow>
            <SettingRow
              label="Versions your key can use"
              description={
                online.versions === null ? (
                  "Loading…"
                ) : online.versions.length === 0 ? (
                  "None yet. Add Bibles to your app on api.bible, then refresh."
                ) : (
                  <>
                    {online.versions.map((v) => v.abbreviation).join(", ")}. Pick one in the{" "}
                    <Link className="font-bold text-accent-fg underline" href="/bible">
                      Bible reader
                    </Link>
                    .
                  </>
                )
              }
            >
              <Button size="sm" variant="ghost" icon={RefreshCw} onClick={() => void online.refreshVersions()}>
                Refresh
              </Button>
            </SettingRow>
            <SettingRow
              label="Requests this session"
              description={`The free plan allows ${API_BIBLE_FREE_CALLS_PER_MONTH.toLocaleString("en")} a month and up to 3 licensed Bibles, for non-commercial use. Each new chapter is one request; chapters you've already opened are reused until you quit.`}
            >
              <span className="text-sm font-bold tabular-nums text-fg">{online.callsThisSession}</span>
            </SettingRow>
          </>
        ) : (
          <SettingRow
            label="Your API.Bible key"
            htmlFor={keyId}
            description="Sign up for free on api.bible, create an app, and paste its key here. Voxlumeo checks it before saving."
            stacked
          >
            <form
              className="flex flex-wrap gap-2"
              onSubmit={async (e) => {
                e.preventDefault();
                if (await online.saveKey(key)) setKey("");
              }}
            >
              <input
                id={keyId}
                type="password"
                autoComplete="off"
                spellCheck={false}
                maxLength={128}
                value={key}
                onChange={(e) => setKey(e.target.value)}
                className="min-h-10 min-w-0 flex-1 rounded-control border border-line-strong bg-surface px-3 text-sm text-fg"
              />
              <Button type="submit" variant="primary" icon={KeyRound} disabled={!key.trim() || online.busy}>
                {online.busy ? "Checking…" : "Save key"}
              </Button>
              <Button type="button" variant="ghost" icon={ExternalLink} onClick={() => online.openPage("keys")}>
                Get a free key
              </Button>
            </form>
          </SettingRow>
        )
      ) : null}
      {online.enabled ? (
        <p className="text-xs text-fg-muted">
          Projecting or broadcasting licensed text needs the publisher&apos;s permission. API.Bible&apos;s terms don&apos;t cover
          it, and some publishers require a separate licence. Bible text from{" "}
          <button type="button" className="font-bold text-accent-fg underline" onClick={() => online.openPage("home")}>
            api.bible
          </button>
          .
        </p>
      ) : null}
      {online.error ? <Notice tone="warning">{online.error}</Notice> : null}
    </SettingGroup>
  );
}
