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
import { useRef, useState, type KeyboardEvent } from "react";

import { searchKey, serviceNames } from "@tonaris/domain";
import { Button } from "@tonaris/ui/components/button";

import { Artwork, artworkSrc } from "./artwork";
import { ChronologyYear } from "./chronology-year";
import { releaseLabel } from "./release-label";
import type { AlbumSelection } from "./selection";

const digits = (n: number) => String(n).padStart(2, "0");

// Keep the active sleeve near the middle. Length and the scrubber refer to the full sorted list.
export function sleeveWindow(total: number, position: number) {
  const start = Math.max(0, Math.min(total - 21, position - 10));
  return { start, end: Math.min(total, start + 21) };
}

export function Gatefold({
  albums,
  links,
  current,
  onOpen,
  selection,
  editing,
  onFocusAlbum,
}: {
  albums: readonly SharedAlbum[];
  links: ReadonlyMap<string, readonly Destination[]>;
  current?: string | undefined;
  onOpen?: (id: string) => void;
  selection?: AlbumSelection | undefined;
  editing?: boolean;
  onFocusAlbum?: (id: string | undefined) => void;
}) {
  const [chosen, setChosen] = useState(current);
  const zoom = useRef<HTMLDialogElement>(null);
  const order = useServiceOrder();
  const scrub = useRef<number | null>(null);
  const [preview, setPreview] = useState<string>();
  const anchor = useRef<number | undefined>(undefined);
  const [indexOpen, setIndexOpen] = useState(false);
  const [query, setQuery] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const touch = useRef<number | null>(null);
  const stage = useRef<HTMLButtonElement>(null);
  const position = Math.max(
    0,
    albums.findIndex((a) => a.id === (current ?? chosen)),
  );
  const album = albums[position];
  if (!album) return null;
  const { start, end } = sleeveWindow(albums.length, position);
  function go(next: number) {
    const item = albums[(next + albums.length) % albums.length];
    if (!item) return;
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
  function navigate(event: KeyboardEvent<HTMLElement>) {
    if (zoom.current?.open) return;
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    if (event.key === "Escape" && indexOpen) {
      event.stopPropagation();
      showIndex(false);
      return;
    }
    if (event.target instanceof HTMLInputElement) return;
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
      if (searchKey([a.title, a.artistCredit, a.originalYear, i + 1].join(" ")).includes(term))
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
      {...pageScroll("view")}
      className="gatefold"
      aria-label="Gatefold"
      onKeyDown={navigate}
      onFocus={() => onFocusAlbum?.(album.id)}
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
        <div className="gatefold-index">
          <input
            type="search"
            aria-label="Find an album in this list"
            placeholder="Album, artist, year or position"
            ref={search}
            value={query}
            onChange={(event) => setQuery(event.currentTarget.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && results[0] !== undefined) {
                go(results[0]);
                showIndex(false);
              }
            }}
          />
          {results.length === 0 && <p className="p-3">No matching albums.</p>}
          {results.map((i) => {
            const item = albums[i];
            return (
              item && (
                <button
                  type="button"
                  key={item.id}
                  onClick={() => {
                    go(i);
                    showIndex(false);
                    stage.current?.focus();
                  }}
                >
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
        </div>
      )}
      <div
        className="spotlight"
        onTouchStart={(event) => {
          touch.current = event.touches[0]?.clientX ?? null;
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
            onPointerMove={(event) => {
              if (
                event.pointerType !== "mouse" ||
                matchMedia("(prefers-reduced-motion: reduce)").matches
              )
                return;
              const node = event.currentTarget;
              const box = node.getBoundingClientRect();
              const x = (event.clientX - box.x) / box.width,
                y = (event.clientY - box.y) / box.height;
              node.style.setProperty(
                "--tilt",
                `perspective(1100px) rotateY(${(x - 0.5) * 6}deg) rotateX(${(0.5 - y) * 6}deg)`,
              );
              node.style.setProperty("--glint", `${x * 100}% ${y * 100}%`);
            }}
            onPointerLeave={(event) => {
              event.currentTarget.style.removeProperty("--tilt");
              event.currentTarget.style.removeProperty("--glint");
            }}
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
              {releaseLabel(album) ?? "Album"}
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
            {previewAlbum.title} · {previewAlbum.originalYear ?? previewAlbum.artistCredit}
          </div>
        )}
        <div className="sleeves">
          {albums.slice(start, end).map((a, i) => (
            <button
              type="button"
              key={a.id}
              title={`${a.title} · ${a.originalYear ?? a.artistCredit}`}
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
                if (event.shiftKey && selection)
                  selection.extend(albums[anchor.current ?? position]?.id ?? album.id, a.id);
                else anchor.current = start + i;
                go(start + i);
              }}
            >
              <span className="sr-only">
                {[`${start + i + 1}. ${a.title}`, a.artistCredit, a.originalYear]
                  .filter(Boolean)
                  .join(", ")}
              </span>
              <span className="sleeve-art">
                <Artwork title={a.title} src={artworkSrc(a)} className="sleeve" />
              </span>
              <span aria-hidden className="sleeve-date">
                {a.originalYear}
              </span>
            </button>
          ))}
        </div>
        {albums.length > 21 && (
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
