import { setLink } from "@/client/sync/links";
import { sent } from "@/client/sync/writer";
import { pageScroll } from "@/common/page-scroll";
import { useConnection, useSyncClient } from "@/features/sync/sync-provider";
import {
  ChevronLeft,
  ChevronRight,
  Ellipsis,
  Expand,
  Image,
  Link2,
  ListMusic,
  Pencil,
  Share2,
  Trash2,
} from "lucide-react";
import { useCallback, useLayoutEffect, useMemo, useRef, useState } from "react";

import { descriptionProblem, type Album, type Container } from "@tonaris/domain";
import { parseLink } from "@tonaris/providers/links";
import { Button } from "@tonaris/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@tonaris/ui/components/dropdown-menu";
import { Field } from "@tonaris/ui/components/field";
import { Input } from "@tonaris/ui/components/input";
import { SegmentedControl } from "@tonaris/ui/components/segmented-control";
import { Textarea } from "@tonaris/ui/components/textarea";

import { ArtworkUrlEditor } from "./album-details";
import { Artwork, artworkSrc } from "./artwork";
import { useCollectionDialogs } from "./collection-dialogs";
import { useMode } from "./collection-mode";
import { useCollectionData } from "./data";
import { useDeleteContainer } from "./delete-containers";
import { useDescriptionPanel } from "./description-panel";
import { nameRefusal } from "./editing";
import { RevealDraft, useInlineDraft } from "./inline-draft";
import { SidePanel } from "./inspector";
import { useInspector } from "./inspector-state";
import type { ListWorkspace } from "./list-dock";
import { ListHeader } from "./list-header";
import { ListStats } from "./list-stats";
import { gapLabels, gaps, listSummary, type Gap } from "./list-summary";
import { usePanorama } from "./panorama";
import { sharingRefusal, useCollectionPlace, useIsShareTop } from "./place";
import { siblingsOf } from "./tree";

function ListTitle({ list }: { list: Container }) {
  const { src, choice } = usePanorama(list.id);
  return (
    <div className="flex items-center gap-3">
      {src && !choice?.headerQuiet && (
        <Artwork title={list.name} src={src} className="size-14 shrink-0" raised />
      )}
      <h2 className="min-w-0 text-title font-medium wrap-anywhere">{list.name}</h2>
    </div>
  );
}

function ListFields({
  list,
  offline,
  nameRef,
}: {
  list: Container;
  offline: boolean;
  nameRef: React.RefObject<HTMLInputElement | null>;
}) {
  const { tree } = useCollectionData();
  const client = useSyncClient();
  const { open } = useDescriptionPanel();
  const name = useInlineDraft<HTMLInputElement>({
    value: list.name,
    opensOn: "typing",
    check: (typed) =>
      nameRefusal(typed, {
        siblings: siblingsOf(tree, list.parentId),
        selfId: list.id,
        parentName: list.parentId === null ? null : (tree.byId.get(list.parentId)?.name ?? null),
      }),
    save: (typed) => {
      if (!client || offline || typed.trim() === list.name) return;
      sent(
        client.containers.update(list.id, (row) => {
          row.name = typed.trim();
        }),
      );
    },
  });
  const description = useInlineDraft<HTMLTextAreaElement>({
    value: list.description ?? "",
    opensOn: "typing",
    check: (typed) => descriptionProblem(typed.trim())?.problem.detail,
    save: (typed) => {
      const next = typed.trim() || null;
      if (!client || offline || next === list.description) return;
      sent(
        client.containers.update(list.id, (row) => {
          row.description = next;
        }),
      );
    },
  });
  return (
    <>
      <Field label="Name" problem={name.refusal}>
        {(control) => (
          <Input
            {...control}
            {...name.props}
            ref={(node) => {
              name.props.ref.current = node;
              nameRef.current = node;
            }}
            disabled={offline}
          />
        )}
      </Field>
      <div className="relative">
        <Field label="Description" problem={description.refusal}>
          {(control) => (
            <Textarea
              {...control}
              {...description.props}
              disabled={offline}
              rows={2}
              className="max-h-48 min-h-14 resize-y"
              placeholder="Add a description"
              onKeyDown={(event) => {
                if (event.key === "Enter" && !event.ctrlKey && !event.metaKey) return;
                description.props.onKeyDown(event);
              }}
            />
          )}
        </Field>
        <Button
          variant="ghost"
          size="icon-sm"
          className="absolute -top-1 right-0"
          aria-label="Expand description"
          title="Expand description"
          disabled={offline}
          onClick={() => {
            if (description.commit()) open(list.id);
          }}
        >
          <Expand aria-hidden />
        </Button>
      </div>
    </>
  );
}

function AlbumShortcut({
  album,
  open,
  last = false,
}: {
  album: Album;
  open: () => void;
  last?: boolean;
}) {
  return (
    <button
      type="button"
      className="group flex w-full min-w-0 items-center gap-3 text-left focus-ring"
      onClick={open}
    >
      <Artwork title={album.title} src={artworkSrc(album)} className="size-10 shrink-0" />
      <span className="min-w-0 flex-1">
        {last && <span className="block text-small text-fg-secondary">Last opened</span>}
        <span className="block truncate font-medium group-hover:underline" title={album.title}>
          {album.title}
        </span>
        {!last && (
          <span className="block truncate text-small text-fg-secondary">{album.artistCredit}</span>
        )}
      </span>
      <ChevronRight className="shrink-0 text-fg-secondary" size={16} aria-hidden />
    </button>
  );
}

function ReviewLink({ album }: { album: Album }) {
  const client = useSyncClient();
  const draft = useInlineDraft<HTMLInputElement>({
    value: "",
    opensOn: "typing",
    check: (text) => {
      if (!text.trim()) return undefined;
      const parsed = parseLink(text.trim());
      return parsed.status === "failed" ? parsed.failure.problem.detail : undefined;
    },
    save: (text) => {
      const url = text.trim();
      if (!client || !url) return;
      const parsed = parseLink(url);
      if (parsed.status === "failed") return;
      const service = parsed.status === "short" ? parsed.service : parsed.link.service;
      sent(setLink(client.links, { albumId: album.id, service, url }));
    },
  });
  return (
    <Field label="Service link" problem={draft.refusal}>
      {(control) => (
        <Input {...control} {...draft.props} type="url" placeholder="Paste an album link" />
      )}
    </Field>
  );
}

/** Mount a bounded number of editors even for a list of thousands of albums. */
function Review({
  albums,
  gap,
  offline,
  open,
}: {
  albums: readonly Album[];
  gap: Gap;
  offline: boolean;
  open: (id: string) => void;
}) {
  const [limit, setLimit] = useState(12);
  return (
    <>
      {!albums.length && (
        <output>Every album has {gap === "artwork" ? "artwork" : "a service link"}.</output>
      )}
      {albums.slice(0, limit).map((album) => (
        <div key={album.id} className="flex flex-col gap-3 border-t border-subtle py-3">
          <AlbumShortcut album={album} open={() => open(album.id)} />
          {!offline &&
            (gap === "artwork" ? <ArtworkUrlEditor album={album} /> : <ReviewLink album={album} />)}
        </div>
      ))}
      {albums.length > limit && <Button onClick={() => setLimit(limit + 12)}>More albums</Button>}
    </>
  );
}

export function ListPanel({
  dock,
  width,
  onResize,
}: {
  dock: ListWorkspace;
  width: number;
  onResize: (width: number) => void;
}) {
  const { list, albums, jump } = dock;
  const { linksByAlbum } = useCollectionData();
  const { albumId, open, close } = useInspector();
  const { containerId, close: closeDescription } = useDescriptionPanel();
  // Hidden editors keep their drafts. Reveal a refused one before returning focus to it.
  const refused = useRef<HTMLElement | null>(null);
  const reveal = useCallback(
    (field: HTMLElement) => {
      if (!albumId && !containerId) {
        field.focus();
        return;
      }
      refused.current = field;
      if (albumId) close();
      if (containerId) closeDescription();
    },
    [albumId, containerId, close, closeDescription],
  );
  useLayoutEffect(() => {
    if (albumId || containerId) return;
    refused.current?.focus();
    refused.current = null;
  }, [albumId, containerId]);
  const { startShare } = useCollectionDialogs();
  const place = useCollectionPlace();
  const isShareTop = useIsShareTop();
  const remove = useDeleteContainer();
  const offline = useConnection() === "offline";
  const { editing } = useMode();
  const [gap, setGap] = useState<Gap>();
  // Review contains editors. Return to the summary when leaving Edit.
  if (!editing && gap) setGap(undefined);
  const nameRef = useRef<HTMLInputElement>(null);
  const renaming = useRef(false);
  const [lastId, setLastId] = useState<string>();
  const last = albums.find((a) => a.id === lastId);
  if (albumId && albumId !== lastId && albums.some((a) => a.id === albumId)) setLastId(albumId);
  const summary = useMemo(() => listSummary(albums, linksByAlbum), [albums, linksByAlbum]);
  const { missing } = summary;
  const available = gaps.filter((k) => missing[k].length > 0);
  function show(id: string) {
    jump(id);
    open(id);
  }
  const actions = gap ? (
    <Button variant="ghost" onClick={() => setGap(undefined)}>
      <ChevronLeft aria-hidden />
      List
    </Button>
  ) : (
    <>
      {sharingRefusal(place, false) === undefined && (
        <Button
          variant="ghost"
          disabled={offline}
          aria-keyshortcuts="Shift+S"
          onClick={() => startShare(list.id)}
        >
          <Share2 aria-hidden />
          Share
        </Button>
      )}
      {editing && (
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <Button variant="ghost" size="icon" aria-label="List actions" disabled={offline} />
            }
          >
            <Ellipsis aria-hidden />
          </DropdownMenuTrigger>
          <DropdownMenuContent
            align="end"
            className="w-44"
            finalFocus={() => {
              if (!renaming.current) return true;
              renaming.current = false;
              nameRef.current?.select();
              return nameRef.current ?? true;
            }}
          >
            <DropdownMenuItem
              onClick={() => {
                renaming.current = true;
              }}
            >
              <Pencil aria-hidden />
              Rename
            </DropdownMenuItem>
            {!isShareTop(list.id) && (
              <DropdownMenuItem className="text-status-danger" onClick={() => remove(list.id)}>
                <Trash2 aria-hidden />
                Delete list
              </DropdownMenuItem>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      )}
    </>
  );
  return (
    <SidePanel
      label={gap ? "Review" : "List"}
      icon={<ListMusic size={16} aria-hidden className="text-fg-secondary" />}
      placement="beside"
      width={width}
      onResize={onResize}
      closing={false}
      actions={actions}
    >
      <RevealDraft value={reveal}>
        <div
          {...pageScroll("list")}
          className="min-h-0 flex-1 overflow-y-auto p-4"
          key={gap ?? "list"}
        >
          {gap ? (
            <>
              <SegmentedControl
                aria-label="Missing details"
                value={gap}
                onValueChange={setGap}
                options={gaps.map((k) => ({
                  value: k,
                  label: `${gapLabels[k]} ${missing[k].length}`,
                }))}
              />
              <h2 className="my-3 font-medium">
                Missing {gap === "artwork" ? "artwork" : "service links"}
              </h2>
              <Review key={gap} albums={missing[gap]} gap={gap} offline={offline} open={show} />
            </>
          ) : (
            <div className="flex min-h-full flex-col gap-3">
              {editing ? (
                <>
                  <ListFields list={list} offline={offline} nameRef={nameRef} />
                  <ListHeader dock={dock} />
                </>
              ) : (
                <ListTitle list={list} />
              )}
              {editing && available.length > 0 && (
                <section className="border-t border-subtle pt-2">
                  <div className="mb-1.5 flex items-center justify-between">
                    <h2 className="font-medium">Missing details</h2>
                    <Button variant="ghost" size="sm" onClick={() => setGap(available[0])}>
                      Review <ChevronRight aria-hidden />
                    </Button>
                  </div>
                  <div className="flex flex-wrap gap-2">
                    {available.map((k) => (
                      <Button key={k} className="text-small" onClick={() => setGap(k)}>
                        {k === "artwork" ? <Image aria-hidden /> : <Link2 aria-hidden />}
                        {gapLabels[k]} <span className="tabular-nums">{missing[k].length}</span>
                      </Button>
                    ))}
                  </div>
                </section>
              )}
              <ListStats summary={summary} jump={(id) => jump(id, true)} />
              {last && (
                <div className="mt-auto border-t border-subtle pt-3">
                  <AlbumShortcut album={last} open={() => show(last.id)} last />
                </div>
              )}
            </div>
          )}
        </div>
      </RevealDraft>
    </SidePanel>
  );
}
