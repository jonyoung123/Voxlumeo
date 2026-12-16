import { z } from "zod";

/**
 * Structured, user-safe error shape shared with the native side
 * (mirrors `src-tauri/src/errors`). Never carries stack traces, paths
 * or transcript content.
 */
export const appErrorSchema = z.object({
  code: z.string().min(1).max(64),
  message: z.string().max(500),
  retryable: z.boolean(),
});

export type AppErrorPayload = z.infer<typeof appErrorSchema>;

export class AppError extends Error {
  readonly code: string;
  readonly retryable: boolean;

  constructor({ code, message, retryable }: AppErrorPayload) {
    super(message);
    this.name = "AppError";
    this.code = code;
    this.retryable = retryable;
  }

  static from(error: unknown, fallbackCode = "unknown"): AppError {
    if (error instanceof AppError) return error;
    const parsed = appErrorSchema.safeParse(error);
    if (parsed.success) return new AppError(parsed.data);
    return new AppError({
      code: fallbackCode,
      message: "Something went wrong. Please try again.",
      retryable: true,
    });
  }
}
