// Shared online-write helper (TS-22, DRIFT-084, DRIFT-130): enforces the canonical 10 s timeout on direct online
// writes and classifies 4xx problem refusals separately from unanswered or transient failures (5xx, 408, 429, network).

import { requestTimeoutMs } from "@/client/sync/transport";

import { problemSchema } from "@tonaris/domain";

/** Statuses that do not settle whether the write ran (same rule as `client/sync/transport.ts`). */
const transientStatuses = new Set([408, 429]);

export type OnlineWriteResult<T> =
  | { status: "ok"; data: T }
  | { status: "refused"; httpStatus: number; detail: string; code: string | undefined }
  | { status: "unanswered"; httpStatus?: number | undefined };

export type EdenResponse<T> = {
  data: T | null;
  error: { status: unknown; value: unknown } | null;
  status: number;
};

/** Options carrying the canonical 10 s timeout signal for an online write request. */
export const onlineWriteFetch = () => ({
  fetch: { signal: AbortSignal.timeout(requestTimeoutMs) },
});

/**
 * Runs a direct online write with the canonical 10 s timeout and classifies the response into `ok`, permanent 4xx
 * `refused`, or `unanswered` (network failure, timeout, 408, 429, or 5xx).
 */
export async function sendOnlineWrite<T>(
  run: (options: { fetch: { signal: AbortSignal } }) => Promise<EdenResponse<T>>,
  fallbackRefusal = "That didn't work. Try again.",
): Promise<OnlineWriteResult<T>> {
  try {
    const response = await run(onlineWriteFetch());
    if (response.data !== null) return { status: "ok", data: response.data };
    const httpStatus =
      typeof response.error?.status === "number" ? response.error.status : response.status;
    if (httpStatus >= 400 && httpStatus < 500 && !transientStatuses.has(httpStatus)) {
      const parsed = problemSchema.safeParse(response.error?.value);
      return {
        status: "refused",
        httpStatus,
        code: parsed.success ? parsed.data.code : undefined,
        detail: parsed.success ? parsed.data.detail || fallbackRefusal : fallbackRefusal,
      };
    }
    return { status: "unanswered", httpStatus };
  } catch {
    return { status: "unanswered" };
  }
}
