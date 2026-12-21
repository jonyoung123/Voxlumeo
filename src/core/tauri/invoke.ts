import { invoke } from "@tauri-apps/api/core";
import type { z } from "zod";
import { AppError } from "@/core/errors/appError";
import { getRuntimeKind } from "./runtime";

/**
 * The only place the frontend calls raw Tauri IPC. Feature services wrap
 * this with typed functions; views and view models never call it directly.
 * Every response is validated against a Zod schema so contract drift
 * surfaces as a typed error instead of undefined behaviour.
 */
export async function invokeCommand<S extends z.ZodType>(
  command: string,
  schema: S,
  args?: Record<string, unknown>,
): Promise<z.infer<S>> {
  return call(schema, () => invoke(command, args));
}

/**
 * Send a user-selected file's bytes as the raw request body (never a path).
 * Header values are percent-encoded so non-ASCII names survive.
 */
export async function invokeUpload<S extends z.ZodType>(
  command: string,
  schema: S,
  bytes: Uint8Array,
  headers: Record<string, string>,
): Promise<z.infer<S>> {
  const encoded = Object.fromEntries(Object.entries(headers).map(([k, v]) => [k, encodeURIComponent(v)]));
  return call(schema, () => invoke(command, bytes, { headers: encoded }));
}

export function nativeUnavailable(): AppError {
  return new AppError({
    code: "native_unavailable",
    message: "This feature needs the Voxlumeo desktop app.",
    retryable: false,
  });
}

async function call<S extends z.ZodType>(
  schema: S,
  run: () => Promise<unknown>,
): Promise<z.infer<S>> {
  if (getRuntimeKind() !== "desktop") throw nativeUnavailable();

  let raw: unknown;
  try {
    raw = await run();
  } catch (error) {
    throw AppError.from(error, "ipc_failed");
  }

  const parsed = schema.safeParse(raw);
  if (!parsed.success) {
    throw new AppError({
      code: "contract_mismatch",
      message: "The desktop service returned an unexpected response.",
      retryable: false,
    });
  }
  return parsed.data;
}
