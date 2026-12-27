// Private collection history and undo (FR-09.6, DRIFT-129, DRIFT-130).
// Extracted from `routes/_workspace/history.tsx` so filtering uses domain search normalization (`latinKey`/`searchText`),
// counts use `count()`, errors use `unreachable`, checkboxes meet DS-15 phone touch targets, and undo writes enforce
// the canonical 10 s timeout and separate permanent 4xx refusals from unanswered retries.

import { api } from "@/api";
import { useNarrowScreen } from "@/common/media";
import { sendOnlineWrite } from "@/common/online-write";
import { PageHeader } from "@/common/page-header";
import { pageScroll } from "@/common/page-scroll";
import { count } from "@/common/words";
import { unreachable } from "@/features/sync/problems";
import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";

import {
  latinKey,
  searchText,
  searchTier,
  syncRetentionMs,
  uuidv7,
  type HistoryPage,
  type Yesterday,
} from "@tonaris/domain";
import { Button } from "@tonaris/ui/components/button";
import { Input } from "@tonaris/ui/components/input";

const retentionDays = Math.round(syncRetentionMs / 86_400_000);

function matchesQuery(path: string, query: string): boolean {
  const key = latinKey(query);
  if (!key) return true;
  return searchTier(key, searchText(path)) !== undefined;
}

function Organization() {
  const [view, setView] = useState<Yesterday>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let current = true;
    void api.v1.history.organization
      .get()
      .then(({ data }) => {
        if (current) {
          if (data) setView(data);
          else setFailed(true);
        }
        return undefined;
      })
      .catch(() => {
        if (current) setFailed(true);
      });
    return () => {
      current = false;
    };
  }, []);
  const [search, setSearch] = useState("");
  if (failed) return <p role="alert">{unreachable}</p>;
  if (!view) return <output>Loading yesterday’s organization…</output>;
  const items = view.items.filter((item) => matchesQuery(item.path, search));
  return (
    <>
      <p>Folders and list sizes on {new Date(view.at).toLocaleString()}.</p>
      {view.partial && (
        <output>
          Some history is missing. Permanently deleted items and earlier changes may leave gaps.
        </output>
      )}
      <label htmlFor="history-search" className="flex flex-col gap-1">
        Filter by name
        <Input
          id="history-search"
          type="search"
          value={search}
          onChange={(event) => setSearch(event.target.value)}
        />
      </label>
      {items.length === 0 && (
        <p>{search ? "No matching folders or lists." : "No folders or lists to show."}</p>
      )}
      <ul className="divide-y divide-subtle">
        {items.map((item) => (
          <li key={item.id} className="flex items-start justify-between gap-2 py-2">
            <bdi className="wrap-anywhere text-fg-primary">{item.path}</bdi>
            <span className="shrink-0">
              {item.count === null ? "Folder" : count(item.count, "album", "albums")}
            </span>
          </li>
        ))}
      </ul>
    </>
  );
}

type Row = HistoryPage["items"][number];
function Recent() {
  const narrow = useNarrowScreen();
  const [pages, setPages] = useState<HistoryPage[]>([]);
  const [selected, setSelected] = useState<Row[]>([]);
  const [retry, setRetry] = useState<string>();
  const [results, setResults] = useState<{ seq: number; message: string }[]>([]);
  const [failed, setFailed] = useState("");
  const [busy, setBusy] = useState(false);
  const [request, setRequest] = useState<{ before?: number }>({});
  useEffect(() => {
    let current = true;
    void api.v1.history
      .get({ query: request })
      .then(({ data }) => {
        if (!current) return undefined;
        if (data) setPages((prev) => (request.before ? [...prev, data] : [data]));
        else setFailed(unreachable);
        return undefined;
      })
      .catch(() => {
        if (current) setFailed(unreachable);
      })
      .finally(() => {
        if (current) setBusy(false);
      });
    return () => {
      current = false;
    };
  }, [request]);

  function load(before?: number) {
    setBusy(true);
    setFailed("");
    if (!before) {
      setRetry(undefined);
      setSelected([]);
      setPages([]);
    }
    setRequest(before ? { before } : {});
  }

  async function undo() {
    const first = selected[0];
    if (!first || busy) return;
    const mutationId = retry ?? uuidv7();
    setBusy(true);
    setFailed("");
    setResults([]);
    const answer = await sendOnlineWrite(
      (options) =>
        api.v1.history.undo.post(
          {
            mutationId,
            batch: first.batch,
            selected: selected.map(({ seq, target }) => ({ seq, target })),
          },
          options,
        ),
      "Check the latest history and choose changes from one batch.",
    );
    if (answer.status === "ok") {
      setResults(
        answer.data.map((r) => ({
          seq: r.seq,
          message:
            (selected.find((item) => item.seq === r.seq)?.target ?? "Item") + " · " + r.message,
        })),
      );
      load();
      return;
    }
    if (answer.status === "refused") {
      setRetry(undefined);
      setFailed(answer.detail);
      setBusy(false);
      return;
    }
    setRetry(mutationId);
    setFailed("Couldn’t confirm the result. Retry to check the same changes.");
    setBusy(false);
  }

  const batches = Map.groupBy(
    pages.flatMap((p) => p.items),
    (row) => row.batch,
  );
  const next = pages.at(-1)?.next;
  return (
    <>
      <p>
        Up to {retentionDays} days of edits to your collection. People with access see changes you
        undo.
      </p>
      {narrow && <p>Use a computer to undo changes.</p>}
      {results.length > 0 && (
        <div aria-live="polite" className="rounded-md border border-subtle p-3 wrap-anywhere">
          <h2 className="text-fg-primary">Undo results</h2>
          <ul>
            {results.map((result) => (
              <li key={result.seq}>{result.message}</li>
            ))}
          </ul>
        </div>
      )}
      {failed && <p role="alert">{failed}</p>}
      {retry && !narrow && (
        <Button className="self-start max-md:h-11" disabled={busy} onClick={() => void undo()}>
          Retry undo
        </Button>
      )}
      {!pages.length && !failed && <output>Loading history…</output>}
      {(pages.length > 0 || failed) && (
        <Button className="self-start max-md:h-11" disabled={busy} onClick={() => load()}>
          Refresh history
        </Button>
      )}
      {pages.length > 0 && batches.size === 0 && <p>No recent changes.</p>}
      {Array.from(batches, ([batch, items]) => {
        const first = items[0];
        if (!first) return null;
        const active = selected[0]?.batch === batch;
        const select = !narrow && items.some((row) => !row.reason);
        return (
          <fieldset
            key={batch}
            className="flex min-w-0 flex-col gap-3 rounded-lg border border-subtle p-4"
          >
            <legend className="px-1 text-fg-primary">
              {new Date(first.at).toLocaleString()} · {count(items.length, "change", "changes")}
            </legend>
            {items.map((row) => (
              <label key={row.seq} className="flex min-h-6 items-start gap-3 wrap-anywhere">
                {!narrow && !row.reason && (
                  <input
                    type="checkbox"
                    className="mt-1 size-4 shrink-0 accent-accent-solid"
                    disabled={busy || !!failed || (selected.length > 0 && !active)}
                    checked={selected.includes(row)}
                    onChange={(event) =>
                      setSelected(
                        event.target.checked
                          ? [...selected, row]
                          : selected.filter((r) => r !== row),
                      )
                    }
                  />
                )}
                <span className="min-w-0">
                  <bdi className="block font-medium text-fg-primary">{row.target}</bdi>
                  {row.details.map((detail) => (
                    <span key={detail} className="block whitespace-pre-wrap">
                      {detail}
                    </span>
                  ))}
                  {row.reason && <span className="block">{row.reason}</span>}
                </span>
              </label>
            ))}
            {select && (
              <Button
                className="self-start max-md:h-11"
                disabled={!active || busy || !!failed}
                onClick={() => void undo()}
              >
                Undo selected
              </Button>
            )}
          </fieldset>
        );
      })}
      {next && (
        <Button
          className="self-start max-md:h-11"
          disabled={busy || !!retry}
          onClick={() => load(next)}
        >
          Older changes
        </Button>
      )}
    </>
  );
}

export function CollectionHistory() {
  const [past, setPast] = useState(false);
  return (
    <>
      <PageHeader title="Collection history" path={[{ to: "/settings/data", label: "Data" }]} />
      <div {...pageScroll("view")} className="min-h-0 flex-1 overflow-y-auto">
        <div className="flex max-w-3xl flex-col gap-4 p-6 text-fg-secondary">
          <Link
            className="inline-flex w-fit items-center underline max-md:min-h-11"
            to="/settings/data"
          >
            Back to Data
          </Link>
          <div className="flex flex-wrap gap-2">
            <Button
              className="max-md:h-11"
              aria-pressed={!past}
              variant={past ? "secondary" : "primary"}
              onClick={() => setPast(false)}
            >
              Recent changes
            </Button>
            <Button
              className="max-md:h-11"
              aria-pressed={past}
              variant={past ? "primary" : "secondary"}
              onClick={() => setPast(true)}
            >
              24 hours ago
            </Button>
          </div>
          {past && <Organization />}
          <div className={past ? "hidden" : "flex flex-col gap-4"}>
            <Recent />
          </div>
        </div>
      </div>
    </>
  );
}
