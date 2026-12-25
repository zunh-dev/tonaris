// The read side of the sync protocol for one signed-in client (TS-23, TS-24, TS-28): bootstrap once, then stream
// the account's changes from that `seq`, handing them to the registered stores, and reconnect with the cursor
// whenever the stream drops. Because the stream replays from the cursor, the snapshot is current at its `seq`, and the
// stream continues from exactly there.
// The stores take changes in batches, never one by one (TON-337): each batch is one write per collection, and one
// rebuild of what the views show. What a connection replays is held back until its `live` event, then applied as one
// batch, so a workspace opened after thousands of changes elsewhere catches up at once rather than freezing; while it
// is held back, `catchingUp` counts it, for the workspace to say so. After `live`, a network chunk's changes are one
// batch.
// With a tab coordinator, the account's tabs share one stream (TS-23). Every tab bootstraps itself; the leader
// streams and relays each batch it applies, its status and `reset` to the others, which apply relayed changes in `seq`
// order and bootstrap again after a gap. When the leader goes, another tab leads and streams from its own cursor.
// With the browser's copy of the collection (stored-copy.ts, TON-288), a tab's first load is the copy, if there is one,
// and the stream continues from its `seq`; every bootstrap and change after that is written to the copy.
// The status is `live` once the stream has replayed what was saved before it connected, which it says with a `live`
// event: a client that started from its copy is current from then on. A follower is live once the leader is and it
// has reached the leader's `seq`; one behind it missed changes relayed before it listened, and bootstraps again.

import { bootstrapSchema, type Bootstrap, type Change } from "@tonaris/domain";

import { readEventStream } from "./event-stream";
import { receive, type ReceivedChange } from "./received";
import { sleep } from "./sleep";
import type { StoredCopy } from "./stored-copy";
import type { TabCoordinator, TabMessage } from "./tabs";

/** A store fed by the engine: the TanStack DB collections (snapshot.ts). */
export type SyncConsumer = {
  /** Replaces everything with a snapshot: on the first bootstrap, and after a `reset`. */
  reset(snapshot: Bootstrap): void;
  /**
   * Applies committed changes, in `seq` order: what arrived together, as the changes saved since a workspace was last
   * open (TON-337). A record changed more than once ends as its last change left it.
   */
  apply(changes: readonly Change[]): void;
};

/** How the client reaches the API: the browser's fetch with credentials, or a test's. */
export type Fetch = (url: string, init?: RequestInit) => Promise<Response>;

export type ConnectionStatus = "stopped" | "connecting" | "live" | "reconnecting" | "signed_out";

export type SyncEngineOptions = {
  apiUrl: string;
  /** The browser's fetch with credentials; tests pass one that adds a session and injects faults. */
  fetch: Fetch;
  /** A cursor to resume from without bootstrapping, as tests do. */
  cursor?: number;
  /**
   * The browser's copy of the collection: loaded instead of the first bootstrap when it has one, then kept current
   * with every bootstrap and change. Being signed out deletes it.
   */
  stored?: StoredCopy;
  /** Reconnect delays: full jitter between 0 and an exponential cap, so a deploy's reconnects spread out. */
  backoff?: { minMs: number; maxMs: number };
  /** Reconnect when nothing, not even a keepalive, arrives for this long. The server sends one every 20 s. */
  silenceMs?: number;
  /** The account's other tabs in this browser, to share one stream with; without it, this tab streams itself. */
  tabs?: TabCoordinator;
  /** How often the leading tab repeats its status, so the others can tell it's awake (TON-137). */
  heartbeatMs?: number;
  /**
   * How long a shown tab hears nothing from the leader before it takes the lead: under the 15 s after which the
   * workspace reads as offline (`connection.ts`).
   */
  leaderSilenceMs?: number;
  /**
   * Lets the page paint before a catch-up is applied, so the notice that says so is on screen while the page is busy
   * (`nextPaint`). Tests leave it out.
   */
  paint?: () => Promise<void>;
  /** Optional first paint, isolated from the authoritative collection (TS-24). */
  preview?: (snapshot: Bootstrap) => (() => void) | undefined;
};

export type SyncEngine = ReturnType<typeof createSyncEngine>;

class StreamClosed extends Error {}
class SignedOut extends Error {}

export function createSyncEngine({
  apiUrl,
  fetch,
  cursor: initialCursor,
  stored,
  backoff = { minMs: 500, maxMs: 30_000 },
  silenceMs = 45_000,
  tabs,
  heartbeatMs = 3_000,
  leaderSilenceMs = 10_000,
  paint = () => Promise.resolve(),
  preview,
}: SyncEngineOptions) {
  const consumers = new Set<SyncConsumer>();
  const statusListeners = new Set<(status: ConnectionStatus) => void>();
  const catchUpListeners = new Set<() => void>();
  /** While a connection replays what was saved before it, the changes it has held back so far (TON-337). */
  let catchingUp: number | undefined;
  const leadListeners = new Set<() => void>();
  /** Whether this tab streams for the others; always, without tabs. */
  let leading = false;
  /** While a follower bootstraps, the relayed changes that arrive meanwhile; undefined otherwise. */
  let relayed: ReceivedChange[] | undefined;
  /** Wakes a waiting follower: it must bootstrap again, or it now leads. */
  let poke: (() => void) | undefined;
  /** Cuts the current backoff short, as when the browser is back online. */
  let nap: AbortController | undefined;
  /** When a follower last heard from the leader. */
  let heardAt = performance.now();
  /** A follower's look at whether its leader has gone silent, taking the lead if so; undefined while leading. */
  let checkLeader: (() => void) | undefined;

  /** Waits out a reconnect delay, unless `reconnect()` cuts it short. */
  const backOff = async (signal: AbortSignal) => {
    const cap = Math.min(backoff.maxMs, backoff.minMs * 2 ** attempt);
    attempt += 1;
    nap = new AbortController();
    await sleep(Math.random() * cap, AbortSignal.any([signal, nap.signal]));
    nap = undefined;
  };
  let waiters: { seq: number; resolve: () => void }[] = [];
  let cursor = initialCursor;
  let status: ConnectionStatus = "stopped";
  let running: AbortController | undefined;
  /** Failed connections since the last good one, for the backoff. */
  let attempt = 0;
  /** Whether the copy is still to be tried: once, for the first load; later loads must reach the server. */
  let fromCopy = stored !== undefined;

  const setCatchingUp = (next: number | undefined) => {
    if (next === catchingUp) return;
    catchingUp = next;
    for (const listener of catchUpListeners) listener();
  };

  const setStatus = (next: ConnectionStatus) => {
    if (next === status) return;
    status = next;
    if (leading) tabs?.post({ type: "status", status: next, seq: cursor });
    for (const listener of statusListeners) listener(next);
  };

  /** Resolves the `awaitSeq` calls the cursor has reached. */
  const advance = (seq: number) => {
    cursor = seq;
    const reached = waiters.filter((waiter) => waiter.seq <= seq);
    waiters = waiters.filter((waiter) => waiter.seq > seq);
    for (const waiter of reached) waiter.resolve();
  };

  /** Applies a batch of changes, in `seq` order, to every store and the browser's copy. */
  const apply = (changes: readonly ReceivedChange[]) => {
    const last = changes.at(-1);
    if (!last) return;
    const rows = changes.filter((change): change is Change => "entity" in change);
    if (rows.length) for (const consumer of consumers) consumer.apply(rows);
    advance(last.seq);
    for (const change of changes) stored?.apply(change);
  };

  /** The session has ended: nothing of it stays in the browser's copy. */
  const signedOut = () => {
    setStatus("signed_out");
    void stored?.forget();
  };

  /** A follower bootstraps again: its cursor no longer continues what the leader relays. */
  const rebootstrap = () => {
    cursor = undefined;
    poke?.();
  };

  /** Changes the leader relayed, applied in `seq` order: those this tab doesn't have yet, if they continue its cursor. */
  function applyRelayed(changes: readonly ReceivedChange[]): void {
    if (cursor === undefined) {
      // One at a time: a catch-up can hold more changes than a call takes arguments.
      if (relayed) for (const change of changes) relayed.push(change);
      return;
    }
    const after = cursor;
    const fresh = changes.filter((change) => change.seq > after);
    if (fresh.length === 0) return;
    if (fresh.every((change, index) => change.seq === after + 1 + index)) apply(fresh);
    else rebootstrap();
  }

  function onMessage(message: TabMessage): void {
    if (leading) {
      // A tab that just opened asks for the status it missed.
      if (message.type === "hello") tabs?.post({ type: "status", status, seq: cursor });
      return;
    }
    if (message.type === "status" && message.status === "signed_out") {
      running?.abort();
      signedOut();
      return;
    }
    if (message.type !== "hello") heardAt = performance.now();
    if (message.type === "changes") applyRelayed(message.changes);
    else if (message.type === "reset") rebootstrap();
    // A leader that stops says so; this tab will lead next, so it keeps its own status.
    else if (message.type === "status" && message.status !== "stopped") followStatus(message);
  }

  /** Takes the leader's status; `live` only once this tab has what the leader has (TON-288). */
  function followStatus({ status: leaders, seq }: Extract<TabMessage, { type: "status" }>): void {
    if (leaders === "live") {
      // Still loading: the hello after the load asks again.
      if (cursor === undefined) return;
      if (seq !== undefined && cursor < seq) {
        rebootstrap();
        return;
      }
    }
    setStatus(leaders);
  }

  let firstLoad = true;
  async function install(snapshot: Bootstrap, signal: AbortSignal) {
    if (signal.aborted) return;
    const close = firstLoad ? preview?.(snapshot) : undefined;
    try {
      if (close) await paint();
      if (signal.aborted) return;
      for (const consumer of consumers) consumer.reset(snapshot);
      advance(snapshot.seq);
      firstLoad = false;
    } finally {
      close?.();
    }
  }

  async function bootstrap(signal: AbortSignal): Promise<void> {
    const response = await fetch(`${apiUrl}/v1/sync/details/bootstrap`, { signal });
    if (response.status === 401) throw new SignedOut();
    if (!response.ok) throw new Error(`bootstrap answered ${response.status}`);
    // Read as text, so the browser's copy keeps the bootstrap as sent, without writing it out again.
    const text = await response.text();
    const snapshot = bootstrapSchema.parse(JSON.parse(text));
    await install(snapshot, signal);
    if (signal.aborted) return;
    stored?.replace(snapshot.seq, text);
  }

  /**
   * Fills the stores: from the browser's copy on the first load, when there is one, so the stream sends only what
   * changed since; otherwise with a bootstrap. A copy the stream can't continue ends in `reset`, and a bootstrap.
   */
  async function load(signal: AbortSignal): Promise<void> {
    if (fromCopy) {
      fromCopy = false;
      const copy = await stored?.load();
      if (signal.aborted) return;
      if (copy) {
        await install(copy, signal);
        return;
      }
    }
    await bootstrap(signal);
  }

  /**
   * Streams from the cursor until the connection ends; `reset` clears the cursor so the loop bootstraps. The replay is
   * held back until `live`, then applied as one batch; after it, each network chunk's changes are (TON-337).
   */
  async function stream(signal: AbortSignal): Promise<void> {
    const connection = new AbortController();
    const stop = () => connection.abort();
    signal.addEventListener("abort", stop, { once: true });
    let silence: ReturnType<typeof setTimeout> | undefined;
    const heard = () => {
      clearTimeout(silence);
      silence = setTimeout(() => connection.abort(new StreamClosed("silent")), silenceMs);
    };
    /** Changes received and not yet applied, in `seq` order, continuing the cursor. */
    let held: ReceivedChange[] = [];
    /** Whether this connection's replay is done. */
    let live = false;
    const flush = () => {
      if (held.length === 0) return;
      const changes = held;
      held = [];
      apply(changes);
      tabs?.post({ type: "changes", changes });
    };
    /** A chunk's events are all read: after `live`, they are applied; before it, the catch-up has grown. */
    const chunkRead = () => {
      if (live) flush();
      else if (held.length > 0) setCatchingUp(held.length);
    };
    try {
      heard();
      // The cursor goes in the query, not in Last-Event-ID: a custom header would make every cross-origin
      // connection wait for a CORS preflight, and the API's CORS rules allow only content-type (TS-102).
      const response = await fetch(`${apiUrl}/v1/sync/details/stream?after=${cursor ?? 0}`, {
        signal: connection.signal,
      });
      if (response.status === 401) throw new SignedOut();
      if (!response.ok || !response.body) throw new Error(`stream answered ${response.status}`);
      attempt = 0;
      for await (const event of readEventStream(response.body, heard, chunkRead)) {
        if (event.event === "reset") {
          // The bootstrap after it replaces what was held back.
          held = [];
          cursor = undefined;
          stored?.clear();
          tabs?.post({ type: "reset" });
          return;
        }
        // The replay is done: applied at once, the stores hold every change saved before this connection (TON-288).
        if (event.event === "live") {
          live = true;
          if (held.length > 0) {
            setCatchingUp(held.length);
            await paint();
            // Stopped or cut meanwhile: what was received is still applied, below, but the stream isn't live.
            if (connection.signal.aborted) return;
          }
          flush();
          setCatchingUp(undefined);
          setStatus("live");
          continue;
        }
        if (event.event !== "change") continue;
        const change = receive(JSON.parse(event.data));
        const at = held.at(-1)?.seq ?? cursor ?? 0;
        if (change.seq <= at) continue;
        // The server sends the log in order; a gap means this connection can't be trusted.
        if (change.seq !== at + 1) throw new Error(`stream skipped from ${at} to ${change.seq}`);
        held.push(change);
      }
    } finally {
      // A connection that ends mid-replay keeps what it received: the next one replays from after it.
      flush();
      setCatchingUp(undefined);
      clearTimeout(silence);
      signal.removeEventListener("abort", stop);
      connection.abort();
    }
  }

  /**
   * A follower: bootstraps, then applies what the leader relays, bootstrapping again whenever its cursor is lost,
   * until this tab leads. A shown tab whose leader has said nothing for `leaderSilenceMs` takes the lead from it, as
   * from a tab the phone suspended while it leads, which would otherwise hold the lock and leave this tab offline
   * (TON-137). Answers the signal that ends this tab's lead, or undefined if the session ended or the tab stopped.
   */
  async function follow(
    signal: AbortSignal,
    coordinator: TabCoordinator,
  ): Promise<AbortSignal | undefined> {
    let granted: AbortSignal | undefined;
    const take = (lead: Promise<AbortSignal>) => {
      void lead.then((lost) => {
        granted ??= lost;
        poke?.();
        return undefined;
      });
    };
    // This tab's turn in the queue, given up if it takes the lead instead.
    const turn = new AbortController();
    take(coordinator.lead(AbortSignal.any([signal, turn.signal])));
    heardAt = performance.now();
    checkLeader = () => {
      if (granted || turn.signal.aborted || signal.aborted || !coordinator.shown()) return;
      if (performance.now() - heardAt < leaderSilenceMs) return;
      turn.abort();
      take(coordinator.lead(signal, { steal: true }));
    };
    const watch = setInterval(() => checkLeader?.(), Math.min(1_000, leaderSilenceMs / 4));
    try {
      return await followUntilLeading(signal, () => granted);
    } finally {
      clearInterval(watch);
      checkLeader = undefined;
    }
  }

  /** The follower's loop: until `granted()` gives the lead, or the session ends (undefined). */
  async function followUntilLeading(
    signal: AbortSignal,
    granted: () => AbortSignal | undefined,
  ): Promise<AbortSignal | undefined> {
    while (!signal.aborted && !granted()) {
      if (cursor === undefined) {
        relayed = [];
        try {
          // oxlint-disable-next-line no-await-in-loop
          await load(signal);
          if (signal.aborted) break;
          attempt = 0;
          const buffered = relayed;
          relayed = undefined;
          applyRelayed(buffered);
          // The leader answers with its status; until then, its silence counts from here.
          heardAt = performance.now();
          tabs?.post({ type: "hello" });
        } catch (error) {
          relayed = undefined;
          if (signal.aborted) break;
          if (error instanceof SignedOut) {
            signedOut();
            return undefined;
          }
          // oxlint-disable-next-line no-await-in-loop
          await backOff(signal);
          continue;
        }
      }
      if (cursor !== undefined && !granted()) {
        // oxlint-disable-next-line no-await-in-loop
        await new Promise<void>((resolve) => {
          poke = resolve;
          signal.addEventListener("abort", () => resolve(), { once: true });
        });
        poke = undefined;
      }
    }
    return signal.aborted ? undefined : granted();
  }

  /**
   * A tab of several: follows until it leads, then streams for the others, repeating its status so they can tell it's
   * awake. If another tab takes the lead from it, as when this tab seemed asleep, it follows again (TON-137).
   */
  async function runTab(coordinator: TabCoordinator, signal: AbortSignal): Promise<void> {
    const unsubscribe = coordinator.subscribe(onMessage);
    try {
      while (!signal.aborted) {
        // oxlint-disable-next-line no-await-in-loop
        const lost = await follow(signal, coordinator);
        if (!lost || signal.aborted) return;
        leading = true;
        coordinator.post({ type: "status", status, seq: cursor });
        for (const listener of leadListeners) listener();
        const beat = setInterval(
          () => coordinator.post({ type: "status", status, seq: cursor }),
          heartbeatMs,
        );
        try {
          // oxlint-disable-next-line no-await-in-loop
          await run(AbortSignal.any([signal, lost]));
        } finally {
          clearInterval(beat);
        }
        leading = false;
      }
    } finally {
      unsubscribe();
    }
  }

  async function run(signal: AbortSignal): Promise<void> {
    while (!signal.aborted) {
      try {
        // oxlint-disable-next-line no-await-in-loop
        if (cursor === undefined) await load(signal);
        if (signal.aborted) break;
        // oxlint-disable-next-line no-await-in-loop
        await stream(signal);
        // A reset bootstraps again at once. Any other end, such as a deploy's, waits a short random pause below, so
        // reconnects spread out (TS-23), and longer while connecting keeps failing.
        if (cursor === undefined) continue;
      } catch (error) {
        if (signal.aborted) break;
        if (error instanceof SignedOut) {
          signedOut();
          return;
        }
      }
      if (signal.aborted) break;
      setStatus("reconnecting");
      // oxlint-disable-next-line no-await-in-loop
      await backOff(signal);
    }
  }

  return {
    /** Registers a store; register every store before `start()`. Returns the unregister function. */
    register(consumer: SyncConsumer): () => void {
      consumers.add(consumer);
      return () => consumers.delete(consumer);
    },

    start(): void {
      if (running) return;
      running = new AbortController();
      setStatus("connecting");
      if (tabs) void runTab(tabs, running.signal);
      else {
        leading = true;
        void run(running.signal);
      }
    },

    stop(): void {
      running?.abort();
      running = undefined;
      setStatus("stopped");
      leading = false;
    },

    /**
     * Tries again now rather than after the current delay, as when the browser is back online or the page is shown
     * again; a follower looks at once whether its leader has gone silent (TON-137).
     */
    reconnect(): void {
      nap?.abort();
      checkLeader?.();
    },

    /** Calls `listener` when this tab starts streaming for the others (TS-23). */
    onLead(listener: () => void): () => void {
      leadListeners.add(listener);
      return () => leadListeners.delete(listener);
    },

    /** Whether this tab holds the stream. */
    get leading(): boolean {
      return leading;
    },

    /** Resolves once the stream has delivered `seq` (TS-24): the change is then in every store. */
    awaitSeq(seq: number): Promise<void> {
      if (cursor !== undefined && cursor >= seq) return Promise.resolve();
      return new Promise((resolve) => waiters.push({ seq, resolve }));
    },

    /** Calls `listener` with every status change; returns the unsubscribe function. */
    onStatus(listener: (status: ConnectionStatus) => void): () => void {
      statusListeners.add(listener);
      return () => statusListeners.delete(listener);
    },

    get status(): ConnectionStatus {
      return status;
    },

    /** Calls `listener` whenever `catchingUp` changes; returns the unsubscribe function. */
    onCatchUp(listener: () => void): () => void {
      catchUpListeners.add(listener);
      return () => catchUpListeners.delete(listener);
    },

    /**
     * While the stream replays the changes saved since this client's cursor, how many it has received; undefined
     * otherwise (TON-337). They are applied together once the replay is done.
     */
    get catchingUp(): number | undefined {
      return catchingUp;
    },

    /** The last `seq` received, or undefined before the first bootstrap. */
    get seq(): number | undefined {
      return cursor;
    },
  };
}

/**
 * Resolves once the browser has painted what is pending, as the catch-up notice before the page gets busy (TON-337).
 * A hidden page paints nothing, so it resolves at once there, and soon if the page is hidden meanwhile.
 */
export function nextPaint(): Promise<void> {
  if (document.hidden) return Promise.resolve();
  return new Promise((resolve) => {
    const fallback = setTimeout(resolve, 100);
    requestAnimationFrame(() =>
      setTimeout(() => {
        clearTimeout(fallback);
        resolve();
      }, 0),
    );
  });
}
