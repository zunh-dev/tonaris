import { saveHeader, type HeaderChoice } from "@/client/sync/views";
import { useSyncClient } from "@/features/sync/sync-provider";
import { Image } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";

import { searchKey, type Album } from "@tonaris/domain";
import { Button } from "@tonaris/ui/components/button";
import { Input } from "@tonaris/ui/components/input";
import { Switch } from "@tonaris/ui/components/switch";
import { cn } from "@tonaris/ui/lib/utils";

import { Artwork, artworkSrc } from "./artwork";
import { useCollectionData } from "./data";
import type { ListWorkspace } from "./list-dock";
import { usePanorama } from "./panorama";

const page = 60;

function headerChoice(choice?: HeaderChoice): HeaderChoice {
  return {
    headerAlbumId: choice?.headerAlbumId ?? null,
    headerPosition: choice?.headerPosition ?? null,
    headerQuiet: choice?.headerQuiet ?? null,
  };
}

export function SetListHeader({ listId, album }: { listId: string; album: Album }) {
  const client = useSyncClient();
  const { views } = useCollectionData();
  if (!artworkSrc(album) || !client) return null;
  const current = headerChoice(views.get(listId));
  return (
    <Button
      size="icon"
      variant="ghost"
      aria-label="Use as list header"
      title="Use as list header"
      aria-pressed={!current.headerQuiet && current.headerAlbumId === album.id}
      onClick={() =>
        saveHeader(client.views, listId, current, {
          ...current,
          headerAlbumId: album.id,
          headerQuiet: null,
        })
      }
    >
      <Image aria-hidden />
    </Button>
  );
}

/** The strip follows the same automatic cover and crop as the panorama. */
export function ListHeader({ dock }: { dock: ListWorkspace }) {
  const { list, position, preview } = dock;
  const client = useSyncClient();
  const { cover, covers, choice } = usePanorama(list.id);
  const [filter, setFilter] = useState("");
  const [offset, setOffset] = useState<number>();
  const cropBase = useRef<HeaderChoice | undefined>(undefined);
  const matches = useMemo(() => {
    const term = searchKey(filter);
    return term
      ? covers.filter((a) => searchKey(a.title + " " + a.artistCredit).includes(term))
      : covers;
  }, [covers, filter]);

  const index = matches.findIndex((a) => a.id === cover?.id);
  // Keep the chosen cover reachable even when it is on a later page.
  const pageStart = (i: number) => Math.floor(Math.max(0, i) / page) * page;
  const start = Math.min(offset ?? pageStart(index), pageStart(matches.length - 1));
  const strip = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const row = strip.current;
    if (!row) return;
    const button = row.querySelector<HTMLButtonElement>('[aria-pressed="true"]');
    row.scrollLeft =
      button && index >= start && index < start + page
        ? button.offsetLeft - (row.clientWidth - button.offsetWidth) / 2
        : 0;
  }, [index, start]);
  if (!cover || !client) return null;
  const current = headerChoice(choice);
  const crop = position ?? current.headerPosition ?? 50;
  const save = (change: Partial<HeaderChoice>, base = current) =>
    saveHeader(client.views, list.id, base, { ...base, ...change });
  function finish(event: React.SyntheticEvent<HTMLInputElement>) {
    if (!cropBase.current) return;
    save({ headerPosition: event.currentTarget.valueAsNumber }, cropBase.current);
    cropBase.current = undefined;
    preview();
  }
  return (
    <section aria-label="Header" className="flex flex-col gap-2 border-t border-subtle pt-2">
      <div className="flex items-center gap-2">
        <span className="font-medium">Header</span>
        <Button
          variant="ghost"
          className="text-small"
          aria-pressed={
            !current.headerAlbumId && !current.headerQuiet && current.headerPosition === null
          }
          onClick={() => save({ headerAlbumId: null, headerQuiet: null, headerPosition: null })}
        >
          Auto
        </Button>
        <label className="ml-auto flex items-center gap-2 text-small text-fg-secondary">
          Color only{" "}
          <Switch
            checked={!!current.headerQuiet}
            onCheckedChange={(on) => save({ headerQuiet: on || null })}
          />
        </label>
      </div>
      {covers.length > page && (
        <Input
          type="search"
          aria-label="Find a header cover"
          placeholder="Album or artist"
          value={filter}
          onChange={(event) => {
            setFilter(event.currentTarget.value);
            setOffset(undefined);
          }}
        />
      )}
      <div ref={strip} className="relative -mx-1 flex gap-2 overflow-x-auto p-1">
        {start > 0 && (
          <Button variant="ghost" onClick={() => setOffset(start - page)}>
            Earlier covers
          </Button>
        )}
        {matches.length === 0 && <span>No matching covers</span>}
        {matches.slice(start, start + page).map((a) => (
          <button
            type="button"
            key={a.id}
            className={cn(
              "shrink-0 rounded-sm focus-ring",
              !current.headerQuiet && a.id === cover.id
                ? "outline-2 outline-offset-2 outline-accent-solid"
                : "opacity-80 hover:opacity-100",
            )}
            aria-label={`Header from ${a.title}`}
            title={a.title}
            aria-pressed={!current.headerQuiet && a.id === cover.id}
            onClick={() => save({ headerAlbumId: a.id, headerQuiet: null })}
          >
            <Artwork title={a.title} src={artworkSrc(a)} className="size-12" />
          </button>
        ))}
        {matches.length > start + page && (
          <Button variant="ghost" onClick={() => setOffset(start + page)}>
            More covers
          </Button>
        )}
      </div>
      <label className="flex items-center gap-3 text-small text-fg-secondary">
        Crop
        <input
          type="range"
          min={0}
          max={100}
          value={crop}
          disabled={!!current.headerQuiet}
          aria-label="Vertical position"
          className="min-w-0 flex-1 accent-accent-solid focus-ring"
          onChange={(event) => {
            cropBase.current ??= current;
            preview(event.currentTarget.valueAsNumber);
          }}
          onPointerUp={finish}
          onKeyUp={finish}
          onBlur={finish}
          onPointerCancel={finish}
        />
        <span className="w-10 text-right tabular-nums">{crop}%</span>
      </label>
    </section>
  );
}
