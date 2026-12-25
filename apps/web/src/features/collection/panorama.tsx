import { saveHeader, type HeaderChoice } from "@/client/sync/views";
import { useSyncClient } from "@/features/sync/sync-provider";
import { GalleryHorizontalEnd, Image, LayoutGrid, Rows3 } from "lucide-react";
import { useMemo, useState, type ReactNode } from "react";

import { entryOrder, searchKey, sortYear, type Album } from "@tonaris/domain";
import { Button } from "@tonaris/ui/components/button";

import { Artwork, artworkSrc } from "./artwork";
import { coversIn } from "./container-covers";
import { CoverWash } from "./cover-wash";
import { useCollectionData } from "./data";
import { useListDock } from "./list-dock";
import { usePresentation } from "./use-presentation";

const coverPageSize = 60;

export type PanoramaAlbum = Pick<
  Album,
  | "id"
  | "title"
  | "artistCredit"
  | "originalYear"
  | "artworkUrl"
  | "isLive"
  | "recordingYearStart"
  | "recordingYearEnd"
> & { artworkSignature?: string | undefined };

// Resolve only against the albums this person can still see. Never persist URLs or signatures in preferences.
export function usePanorama(
  key: string | undefined,
  draft?: HeaderChoice,
  visibleAlbums?: readonly PanoramaAlbum[],
) {
  const data = useCollectionData();
  const choice = draft ?? (key ? data.views.get(key) : undefined);
  const albums = useMemo<readonly PanoramaAlbum[]>(() => {
    if (visibleAlbums !== undefined) return visibleAlbums;
    if (!key) return [];
    if (key === "unsorted") return data.unsortedAlbums;
    const node = data.tree.byId.get(key);
    if (!node) return [];
    const unique = new Map<string, Album>();
    for (const album of coversIn(
      node,
      {
        children: (id) => data.tree.children.get(id) ?? [],
        albums: (id) =>
          (data.entriesByList.get(id) ?? [])
            .toSorted(entryOrder)
            .flatMap((entry) => data.albumsById.get(entry.albumId) ?? []),
      },
      Infinity,
    ))
      unique.set(album.id, album);
    return [...unique.values()];
  }, [key, data, visibleAlbums]);
  const covers = useMemo(() => albums.filter((a) => artworkSrc(a)), [albums]);
  const cover = covers.find((a) => a.id === choice?.headerAlbumId) ?? covers[0];
  return { albums, covers, cover, src: cover && artworkSrc(cover), choice };
}

function LayoutButtons({ viewKey }: { viewKey: string }) {
  const { presentation, choose } = usePresentation(viewKey, "albums");
  const active = presentation.gatefold ? "gatefold" : presentation.layout;
  return (
    <fieldset className="layout-buttons" aria-label="Album view">
      {(
        [
          ["grid", "Grid", LayoutGrid],
          ["rows", "Rows", Rows3],
          ["gatefold", "Gatefold", GalleryHorizontalEnd],
        ] as const
      ).map(([id, name, Icon]) => (
        <button
          key={id}
          type="button"
          aria-label={name}
          title={name}
          aria-pressed={active === id}
          onClick={() => choose(id === "gatefold" ? { gatefold: true } : { layout: id })}
        >
          <Icon size={16} aria-hidden />
          <span>{name}</span>
        </button>
      ))}
    </fieldset>
  );
}

export function Panorama({
  viewKey,
  title,
  children,
  editing,
  canEditHeader = editing,
  folder,
  add,
  albums: visibleAlbums,
}: {
  viewKey: string;
  title: string;
  children: ReactNode;
  editing: boolean;
  canEditHeader?: boolean;
  folder: boolean;
  add?: ReactNode;
  albums?: readonly PanoramaAlbum[];
}) {
  const client = useSyncClient();
  const [edit, setEdit] = useState<{ initial: HeaderChoice; draft: HeaderChoice }>();
  const draft = edit?.draft;
  function setDraft(next?: HeaderChoice) {
    setEdit(next ? { initial: edit?.initial ?? next, draft: next } : undefined);
  }
  const { albums, cover, covers, src, choice } = usePanorama(
    viewKey,
    canEditHeader ? draft : undefined,
    visibleAlbums,
  );
  const [filter, setFilter] = useState("");
  const [limit, setLimit] = useState(coverPageSize);
  const matches = useMemo(() => {
    const term = searchKey(filter);
    return term
      ? covers.filter((a) => searchKey([a.title, a.artistCredit].join(" ")).includes(term))
      : covers;
  }, [covers, filter]);
  const years = useMemo(() => {
    const known = albums.flatMap((a) => sortYear(a) ?? []);
    if (!known.length) return "";
    const first = known.reduce((a, b) => Math.min(a, b));
    const last = known.reduce((a, b) => Math.max(a, b));
    return first === last ? String(first) : `${first}–${last}`;
  }, [albums]);
  const dock = useListDock();
  const crop =
    (dock?.list.id === viewKey ? dock.position : undefined) ?? choice?.headerPosition ?? 50;
  const direct = !folder && albums.length > 0;
  return (
    <div data-page-chrome className="panorama" data-editing={editing}>
      <div className="panorama-top">
        <CoverWash key={src} src={src} />
        {src && !choice?.headerQuiet && (
          <img
            alt=""
            className="panorama-art"
            src={src}
            ref={(element) => {
              if (element) element.style.objectPosition = `center ${crop}%`;
            }}
            onError={(event) => {
              event.currentTarget.hidden = true;
            }}
            key={src}
          />
        )}
        {children}
        <div className="panorama-heading">
          <div className="min-w-0">
            <div className="panorama-name" title={title} aria-hidden>
              {title}
            </div>
            <div className="panorama-info">
              {albums.length} {albums.length === 1 ? "album" : "albums"}
              {years && <span>{years}</span>}
            </div>
          </div>
          {canEditHeader && cover && (
            <Button
              variant="ghost"
              aria-label="Edit header"
              title="Edit header"
              aria-expanded={!!draft}
              onClick={() => {
                setFilter("");
                setLimit(coverPageSize);
                setDraft(
                  draft
                    ? undefined
                    : {
                        headerAlbumId: choice?.headerAlbumId ?? null,
                        headerPosition: choice?.headerPosition ?? null,
                        headerQuiet: choice?.headerQuiet ?? null,
                      },
                );
              }}
            >
              <Image aria-hidden />
              <span>Header</span>
            </Button>
          )}
        </div>
      </div>
      {draft && canEditHeader && (
        <div className="header-editor">
          <div className="flex flex-wrap items-center gap-2">
            <Button
              variant="ghost"
              aria-pressed={!draft.headerAlbumId && !draft.headerQuiet}
              onClick={() =>
                setDraft({ headerAlbumId: null, headerPosition: null, headerQuiet: null })
              }
            >
              Auto
            </Button>
            <Button
              variant="ghost"
              aria-pressed={!!draft.headerQuiet}
              onClick={() => setDraft({ ...draft, headerQuiet: draft.headerQuiet ? null : true })}
            >
              Color only
            </Button>
            <span className="min-w-0 flex-1 truncate">{cover?.title}</span>
            <Button variant="secondary" onClick={() => setDraft(undefined)}>
              Cancel
            </Button>
            <Button
              variant="primary"
              onClick={() => {
                if (client && edit) saveHeader(client.views, viewKey, edit.initial, draft);
                setDraft(undefined);
              }}
            >
              Done
            </Button>
          </div>
          {covers.length > coverPageSize && (
            <input
              type="search"
              aria-label="Find a header cover"
              placeholder="Album or artist"
              value={filter}
              onChange={(event) => {
                setFilter(event.currentTarget.value);
                setLimit(coverPageSize);
              }}
            />
          )}
          <div className="flex gap-2 overflow-x-auto p-1">
            {matches.length === 0 && <span>No matching covers</span>}
            {matches.slice(0, limit).map((a) => (
              <button
                type="button"
                key={a.id}
                aria-label={`Header from ${a.title}`}
                title={a.title}
                aria-pressed={!draft.headerQuiet && cover?.id === a.id}
                onClick={() => setDraft({ ...draft, headerAlbumId: a.id, headerQuiet: null })}
              >
                <Artwork title={a.title} src={artworkSrc(a)} className="size-12" />
              </button>
            ))}
            {matches.length > limit && (
              <Button variant="secondary" onClick={() => setLimit(limit + coverPageSize)}>
                More covers
              </Button>
            )}
          </div>
          {!draft.headerQuiet && (
            <label className="flex items-center gap-3">
              Vertical position
              <input
                className="min-w-0 flex-1"
                type="range"
                min={0}
                max={100}
                value={crop}
                onChange={(event) =>
                  setDraft({ ...draft, headerPosition: event.currentTarget.valueAsNumber })
                }
              />
            </label>
          )}
        </div>
      )}
      {direct && (
        <div className="panorama-toolbar">
          {add}
          <LayoutButtons viewKey={viewKey} />
        </div>
      )}
    </div>
  );
}
