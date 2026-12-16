"use client";

import { useEffect, useState } from "react";
import { AppError } from "@/core/errors/appError";
import { getAppInfo, type AppInfo } from "@/core/tauri/appInfo";
import { getRuntimeKind, type RuntimeKind } from "@/core/tauri/runtime";

export type AboutState =
  | { status: "loading" }
  | { status: "browser" }
  | { status: "ready"; info: AppInfo }
  | { status: "error"; message: string };

export function useAboutInfo(): { runtime: RuntimeKind | null; about: AboutState } {
  const [runtime, setRuntime] = useState<RuntimeKind | null>(null);
  const [about, setAbout] = useState<AboutState>({ status: "loading" });

  useEffect(() => {
    const kind = getRuntimeKind();
    let cancelled = false;
    // Runtime is only knowable on the client; resolve it after mount.
    queueMicrotask(() => {
      if (cancelled) return;
      setRuntime(kind);
      if (kind === "browser") setAbout({ status: "browser" });
    });
    if (kind === "desktop") {
      getAppInfo()
        .then((info) => !cancelled && setAbout({ status: "ready", info }))
        .catch((error: unknown) => !cancelled && setAbout({ status: "error", message: AppError.from(error).message }));
    }
    return () => {
      cancelled = true;
    };
  }, []);

  return { runtime, about };
}
