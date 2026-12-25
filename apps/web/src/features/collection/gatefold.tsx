import { useMediaQuery } from "@/common/media";
import { pageScroll } from "@/common/page-scroll";
import type { SharedAlbum } from "@/features/guest/share-content";
import { ServiceAnchor, type Destination } from "@/features/open/service-anchor";
import { ordered, useServiceOrder } from "@/features/open/service-choices";
import {
  ArrowLeft,
  ArrowRight,
  ArrowUpRight,
  ListFilter,
  PanelRight,
  Maximize2,
  X,
} from "lucide-react";
import { useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";

import { searchKey, serviceNames } from "@tonaris/domain";
import { Button } from "@tonaris/ui/components/button";

import { Artwork, artworkSrc } from "./artwork";
import { ChronologyYear } from "./chronology-year";
import { directionOf } from "./grid-keys";
import { useListDock } from "./list-dock";
import { chronology, groupNames, type Direction, type ReleaseGroup, type Section } from "./order";
import { ReadDescription } from "./read-description";
import { releaseLabel } from "./release-label";
import type { AlbumSelection } from "./selection";

const digits = (n: number) => String(n).padStart(2, "0");

// Keep the active sleeve near the middle. Length and the scrubber refer to the full sorted list.
function sleeveWindow(total: number, position: number, capacity: number) {
  const start = Math.max(0, Math.min(total - capacity, position - Math.floor(capacity / 2)));
  return { start, end: Math.min(total, start + capacity) };
}

// Reserve a 44px target and 2px gap per sleeve on touch screens, plus the active outline.
// Use the actual strip width, since a shared view and a list have different gutters.
function useSleeves(hasAlbums: boolean) {
  const strip = useRef<HTMLDivElement>(null);
  const touch = useMediaQuery("(max-width: 767px), (pointer: coarse)", false);
  const [capacity, setCapacity] = useState(1);
  useLayoutEffect(() => {
    const node = strip.current;
    if (!touch || !node || !hasAlbums) return undefined;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setCapacity(Math.max(1, Math.floor((entry.contentRect.width - 8 + 2) / 46)));
    });
    observer.observe(node);
    return () => observer.disconnect();
  }, [touch, hasAlbums]);
  return { strip, capacity: touch ? capacity : 21 };
}

/** Keep the release groups accessible even when the last visible one is collapsed. */
export function GatefoldGroups({
  sections,
  collapsed,
  onToggle,
}: {
  sections: readonly Section<SharedAlbum>[];
  collapsed?: ReadonlySet<ReleaseGroup>;
  onToggle?: (group: ReleaseGroup) => void;
}) {
  if (!sections[0]?.group) return null;
  return (
    <fieldset aria-label="Release groups" className="gatefold-groups">
      {sections.map(({ group, albums }) => {
        if (!group) return null;
        const label = (
          <>
            {groupNames[group]} <span className="tabular-nums">{albums.length}</span>
          </>
        );
        return onToggle ? (
          <Button
            key={group}
            variant="ghost"
            aria-expanded={!collapsed?.has(group)}
            onClick={() => onToggle(group)}
          >
            {label}
          </Button>
        ) : (
          <span key={group}>{label}</span>
        );
      })}
    </fieldset>
  );
}

export function Gatefold({
  albums,
  links,
  current,
  onOpen,
  selection,
  editing,
  onFocusAlbum,
  onMove,
}: {
  albums: readonly SharedAlbum[];
  links: ReadonlyMap<string, readonly Destination[]>;
  current?: string | undefined;
  onOpen?: (id: string) => void;
  selection?: AlbumSelection | undefined;
  editing?: boolean;
  onFocusAlbum?: (id: string | undefined) => void;
  onMove?: ((id: string, to: Direction) => boolean) | undefined;
}) {
  // Albums and saved positions can arrive separately. Until someone chooses a
  // cover, follow the first position through both updates (FR-04.3).
  const [chosen, setChosen] = useState(current);
  const zoom = useRef<HTMLDialogElement>(null);
  const order = useServiceOrder();
  const scrub = useRef<number | null>(null);
  const [preview, setPreview] = useState<string>();
  const [indexOpen, setIndexOpen] = useState(false);
  const [query, setQuery] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const touch = useRef<number | null>(null);
  const stage = useRef<HTMLButtonElement>(null);
  const selected = current ?? chosen;
  const position =
    selected === undefined
      ? 0
      : Math.max(
          0,
          albums.findIndex((a) => a.id === selected),
        );
  const album = albums[position];
  const { strip, capacity } = useSleeves(!!album);
  const region = useRef<HTMLElement>(null);
  const activeId = album?.id;
  const dock = useListDock();
  const target = dock?.target;
  const ready = target && albums.some((a) => a.id === target);
  if (ready && (chosen !== target || preview !== undefined)) {
    setChosen(target);
    setPreview(undefined);
  }
  useLayoutEffect(() => {
    if (ready) dock?.jump();
  }, [ready, dock]);
  useLayoutEffect(() => {
    if (region.current?.contains(document.activeElement)) onFocusAlbum?.(activeId);
  }, [activeId, onFocusAlbum]);
  if (!album) return null;
  const { start, end } = sleeveWindow(albums.length, position, capacity);
  function go(next: number) {
    const item = albums[(next + albums.length) % albums.length];
    if (!item) return;
    // A long jump can unmount the focused sleeve. Move to a stable control first.
    if (strip.current?.contains(document.activeElement))
      stage.current?.focus({ preventScroll: true });
    setChosen(item.id);
    onFocusAlbum?.(item.id);
    if (current && item.id !== current) onOpen?.(item.id);
  }
  function showIndex(open: boolean) {
    setIndexOpen(open);
    setQuery("");
    if (open) requestAnimationFrame(() => search.current?.focus());
    else trigger.current?.focus();
  }
  function chooseResult(i: number) {
    setIndexOpen(false);
    setQuery("");
    // Focus fires synchronously with the previous render's ID. Select the new ID last.
    stage.current?.focus();
    go(i);
  }
  function navigate(event: KeyboardEvent<HTMLElement>) {
    // A description opens in a portal. Its keys belong to the dialog.
    if (
      zoom.current?.open ||
      !(event.target instanceof Node) ||
      !event.currentTarget.contains(event.target)
    )
      return;
    const move = directionOf(event);
    if (move && onMove && !indexOpen && activeId && !(event.target instanceof HTMLInputElement)) {
      event.preventDefault();
      event.stopPropagation();
      // Keep following this album when it moves, including the first album on entry.
      setChosen(activeId);
      onMove(activeId, move);
      return;
    }
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    if (event.key === "Escape" && indexOpen) {
      event.stopPropagation();
      showIndex(false);
      return;
    }
    // WebKit can navigate back on Backspace when a search result has focus.
    if (indexOpen && event.key === "Backspace" && event.target instanceof HTMLButtonElement)
      event.preventDefault();
    if (indexOpen || event.target instanceof HTMLInputElement) return;
    switch (event.key) {
      case "ArrowLeft":
      case "k":
        go(position - 1);
        break;
      case "ArrowRight":
      case "j":
        go(position + 1);
        break;
      case "Home":
        go(0);
        break;
      case "End":
        go(albums.length - 1);
        break;
      case "/":
        showIndex(true);
        break;
      default:
        return;
    }
    event.preventDefault();
    event.stopPropagation();
  }
  const results: number[] = [];
  if (indexOpen) {
    const term = searchKey(query);
    for (const [i, a] of albums.entries()) {
      if (
        searchKey(
          [a.title, a.artistCredit, a.originalYear, chronology(a).year, i + 1].join(" "),
        ).includes(term)
      )
        results.push(i);
      if (results.length >= 50) break;
    }
  }
  const src = artworkSrc(album);
  const previewAlbum = preview ? albums.slice(start, end).find((a) => a.id === preview) : undefined;
  const cover = (
    <Artwork key={album.id} title={album.title} src={src} raised eager className="w-full" />
  );
  const destinations = ordered(links.get(album.id), order);
  const advance = (next: boolean) => (
    <Button
      variant="ghost"
      size="icon"
      className={next ? "advance forward" : "advance back"}
      aria-label={next ? "Next album" : "Previous album"}
      disabled={albums.length === 1}
      onClick={() => go(position + (next ? 1 : -1))}
    >
      {next ? <ArrowRight aria-hidden /> : <ArrowLeft aria-hidden />}
    </Button>
  );
  return (
    // The keyboard handlers delegate from all the album controls inside this named region.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <section
      ref={region}
      {...pageScroll("view")}
      className="gatefold"
      aria-label="Gatefold"
      onKeyDown={navigate}
      onFocus={(event) => {
        // Looking through the index alone does not choose an album.
        if (event.target === trigger.current || event.target.closest(".gatefold-index")) return;
        // Keep the focused album through a reorder from the command palette.
        setChosen(album.id);
        onFocusAlbum?.(album.id);
      }}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) onFocusAlbum?.(undefined);
      }}
    >
      {src && (
        <div className="spotlight-light" aria-hidden>
          <img
            key={src}
            src={src}
            alt=""
            onError={(event) => {
              event.currentTarget.hidden = true;
            }}
          />
        </div>
      )}
      <div className="gatefold-tools">
        <span className="tabular-nums">
          {digits(position + 1)} / {digits(albums.length)}
        </span>
        <Button
          ref={trigger}
          variant="ghost"
          aria-expanded={indexOpen}
          onClick={() => showIndex(!indexOpen)}
        >
          <ListFilter aria-hidden />
          Index
        </Button>
        {selection && (
          <Button
            variant="ghost"
            aria-pressed={selection.has(album.id)}
            onClick={() => selection.toggle(album.id)}
          >
            {selection.has(album.id) ? "Selected" : "Select"}
          </Button>
        )}
      </div>
      {indexOpen && (
        <dialog open className="gatefold-index" aria-label="Album index">
          <input
            type="search"
            aria-label="Find an album in this list"
            placeholder="Album, artist, year or position"
            ref={search}
            value={query}
            onChange={(event) => setQuery(event.currentTarget.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && results[0] !== undefined) {
                event.preventDefault();
                event.stopPropagation();
                chooseResult(results[0]);
              }
            }}
          />
          {results.length === 0 && <p className="p-3">No matching albums.</p>}
          {results.map((i) => {
            const item = albums[i];
            return (
              item && (
                <button type="button" key={item.id} onClick={() => chooseResult(i)}>
                  <span className="tabular-nums">{digits(i + 1)}</span>
                  <Artwork title={item.title} src={artworkSrc(item)} className="size-9" />
                  <span className="truncate">
                    {item.title} · {item.artistCredit}
                  </span>
                  <ChronologyYear album={item} />
                </button>
              )
            );
          })}
          {results.length === 50 && (
            <p className="p-3">Showing the first 50 matches. Type to narrow the list.</p>
          )}
        </dialog>
      )}
      <div
        className="spotlight"
        onTouchStart={(event) => {
          touch.current =
            event.target instanceof Node && event.currentTarget.contains(event.target)
              ? (event.touches[0]?.clientX ?? null)
              : null;
        }}
        onTouchEnd={(event) => {
          const x = event.changedTouches[0]?.clientX;
          if (touch.current !== null && x !== undefined && Math.abs(x - touch.current) > 48)
            go(position + (x < touch.current ? 1 : -1));
          touch.current = null;
        }}
      >
        <div className="spotlight-stage">
          {advance(false)}
          <button
            ref={stage}
            type="button"
            className="spotlight-art"
            aria-label={onOpen ? `Open ${album.title}` : `Enlarge ${album.title}`}
            onClick={() => {
              if (onOpen) {
                setChosen(album.id);
                onOpen(album.id);
              } else zoom.current?.showModal();
            }}
          >
            {cover}
          </button>
          {advance(true)}
        </div>
        <div className="spotlight-copy">
          <div aria-live="polite" aria-atomic="true">
            <h2 key={album.id} title={album.title}>
              {album.title}
            </h2>
            <p className="spotlight-type">
              <strong>{album.artistCredit}</strong> · <ChronologyYear album={album} /> ·{" "}
              {releaseLabel(album) ?? (album.releaseType === "album" ? "Album" : "Unclassified")}
            </p>
          </div>
          <div className="spotlight-actions">
            {destinations.map((link, index) => (
              <ServiceAnchor
                key={link.service}
                link={link}
                aria-label={`Open '${album.title}' in ${serviceNames[link.service]}`}
                data-slot="service-link"
              >
                {index === 0 ? "Open in " : ""}
                {serviceNames[link.service]} <ArrowUpRight size={15} aria-hidden />
              </ServiceAnchor>
            ))}
            {!onOpen && album.description && <ReadDescription key={album.id} album={album} />}
            {onOpen && !current && (
              <Button
                variant="secondary"
                onClick={() => {
                  setChosen(album.id);
                  onOpen(album.id);
                }}
              >
                <PanelRight aria-hidden />
                {editing ? "Edit album" : "Details"}
              </Button>
            )}
            {onOpen && src && (
              <Button
                aria-label="Enlarge artwork"
                variant="secondary"
                size="icon"
                onClick={() => zoom.current?.showModal()}
              >
                <Maximize2 aria-hidden />
              </Button>
            )}
          </div>
        </div>
        <dialog ref={zoom} className="spotlight-zoom" aria-label={album.title}>
          <button type="button" aria-label="Close artwork" onClick={() => zoom.current?.close()}>
            <X aria-hidden />
            {cover}
          </button>
        </dialog>
      </div>
      <div className="sleeve-selector">
        {previewAlbum && (
          <div className="sleeve-preview">
            {previewAlbum.title} · {chronology(previewAlbum).year}
          </div>
        )}
        <div ref={strip} className="sleeves">
          {albums.slice(start, end).map((a, i) => (
            <button
              type="button"
              key={a.id}
              title={`${a.title} · ${chronology(a).year}`}
              tabIndex={a.id === album.id ? 0 : -1}
              aria-current={a.id === album.id}
              data-marked={selection?.has(a.id)}
              onPointerDown={(event) => {
                if (event.button !== 0) return;
                scrub.current = event.clientX;
                if (event.currentTarget.hasPointerCapture(event.pointerId))
                  event.currentTarget.releasePointerCapture(event.pointerId);
              }}
              onPointerEnter={(event) => {
                if (event.pointerType === "mouse") setPreview(a.id);
                if (
                  event.buttons === 1 &&
                  scrub.current !== null &&
                  Math.abs(event.clientX - scrub.current) > 5
                ) {
                  scrub.current = event.clientX;
                  go(start + i);
                }
              }}
              onPointerUp={() => {
                scrub.current = null;
              }}
              onPointerCancel={() => {
                scrub.current = null;
              }}
              onPointerLeave={() => setPreview(undefined)}
              onClick={(event) => {
                if (event.shiftKey && selection) selection.extend(album.id, a.id);
                go(start + i);
              }}
            >
              <span className="sr-only">
                {[`${start + i + 1}. ${a.title}`, a.artistCredit, chronology(a).year]
                  .filter(Boolean)
                  .join(", ")}
              </span>
              <span className="sleeve-art">
                <Artwork title={a.title} src={artworkSrc(a)} className="sleeve" />
              </span>
              <span aria-hidden className="sleeve-date">
                {chronology(a).year}
              </span>
            </button>
          ))}
        </div>
        {albums.length > capacity && (
          <input
            type="range"
            min={1}
            max={albums.length}
            value={position + 1}
            aria-label="Album position"
            aria-valuetext={album.title}
            onChange={(event) => go(event.target.valueAsNumber - 1)}
          />
        )}
      </div>
    </section>
  );
}
