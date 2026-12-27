// The web app's typed API client: Eden treaty over the API's `type App` (TS-29). The import is type-only,
// so no server code reaches the web bundle; oxlint rejects value imports from @tonaris/api.

import { treaty } from "@elysia/eden";
import { getGlobalStartContext } from "@tanstack/react-start";

import type { App } from "@tonaris/api";
import { problemSchema } from "@tonaris/domain";

import { requestTimeoutMs } from "./client/sync/transport";
import { apiUrl, clientIpHeader } from "./config";
import { problemSentence } from "./features/sync/problems";

export type ApiClient = ReturnType<typeof createApiClient>;

const writeMethods = new Set(["POST", "PUT", "PATCH", "DELETE"]);

/**
 * `baseUrl` is the API origin: `API_INTERNAL_URL` on the server (TS-03), the public API URL in the browser.
 * Requests carry the session cookie, which the API accepts from the web origin only (TS-08, TS-102).
 * Direct online writes automatically get TS-22's 10 s timeout when the caller omits a signal (DRIFT-130).
 */
export function createApiClient(baseUrl: string, options: { fetcher?: typeof fetch } = {}) {
  const baseFetch = options.fetcher ?? fetch;
  const fetcher: typeof fetch = Object.assign(
    (input: Parameters<typeof fetch>[0], init?: Parameters<typeof fetch>[1]) => {
      const method = (init?.method ?? "GET").toUpperCase();
      if (!init?.signal && writeMethods.has(method)) {
        return baseFetch(input, { ...init, signal: AbortSignal.timeout(requestTimeoutMs) });
      }
      return baseFetch(input, init);
    },
    { preconnect: baseFetch.preconnect },
  );
  return treaty<App>(baseUrl, { fetcher, fetch: { credentials: "include" } });
}

/**
 * On the server, the visitor's address in the header the API reads it from, so the API's per-address limits, such as
 * guests' views (TS-104), count the visitor rather than this server. Nothing in the browser, whose requests arrive
 * with their own address.
 */
export function visitorHeaders(): Record<string, string> {
  const visitor = getGlobalStartContext()?.visitor;
  return clientIpHeader && visitor ? { [clientIpHeader]: visitor } : {};
}

/** The browser's client. */
export const api = createApiClient(apiUrl);

/** An API refusal's sentence (its problem's `detail`), `fallback` when it has none, or undefined without an error. */
export function refusalOf(error: { value: unknown } | null, fallback: string): string | undefined {
  if (!error) return undefined;
  return problemSentence(problemSchema.safeParse(error.value).data, fallback);
}
