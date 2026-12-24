import {
  ArrowRight,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Folder,
  GalleryHorizontalEnd,
  LayoutGrid,
  ListMusic,
  Rows3,
  X,
} from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";

import type { LandingAlbum } from "./albums";
import { Cover, SampleLinks, Sky, shelves } from "./samples";

type Selector = {
  items: readonly LandingAlbum[];
  chosen: LandingAlbum;
  select: (album: LandingAlbum) => void;
};
const digits = (n: number) => String(n).padStart(2, "0");
function shift({ items, chosen, select }: Selector, delta: number) {
  const item = items[(items.indexOf(chosen) + delta + items.length) % items.length];
  if (item) select(item);
}
export function AlbumRail(props: Selector) {
  const { items, chosen, select } = props;
  useEffect(() => {
    function key(event: KeyboardEvent) {
      if (
        event.defaultPrevented ||
        event.ctrlKey ||
        event.metaKey ||
        event.altKey ||
        document.querySelector("dialog[open]")
      )
        return;
      if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
        event.preventDefault();
        shift(props, event.key === "ArrowLeft" ? -1 : 1);
      }
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [props]);
  return (
    <>
      <fieldset className="albums" aria-label="Choose an album" data-count={items.length}>
        {items.map((album) => (
          <button
            type="button"
            className="tile"
            key={album.id}
            aria-label={album.title}
            title={album.title + " · " + album.year}
            aria-pressed={album.id === chosen.id}
            onClick={() => select(album)}
          >
            <Cover album={album} />
          </button>
        ))}
      </fieldset>
      <div className="row arrows">
        <span className="number">
          {digits(items.indexOf(chosen) + 1)}{" "}
          <span className="muted">/ {digits(items.length)}</span>
        </span>
        <button
          type="button"
          className="round"
          aria-label="Previous album"
          onClick={() => shift(props, -1)}
        >
          <ChevronLeft className="ico" aria-hidden />
        </button>
        <button
          type="button"
          className="round"
          aria-label="Next album"
          onClick={() => shift(props, 1)}
        >
          <ChevronRight className="ico" aria-hidden />
        </button>
      </div>
    </>
  );
}
export function HeroCover(props: Selector & { href?: string }) {
  const start = useRef<number | null>(null);
  const zoom = useRef<HTMLDialogElement>(null);
  const { chosen, href } = props;
  const handlers = {
    className: "featureCover swipe",
    onTouchStart: (event: React.TouchEvent) => {
      start.current = event.touches[0]?.clientX ?? null;
    },
    onTouchEnd: (event: React.TouchEvent) => {
      const x = event.changedTouches[0]?.clientX;
      if (x !== undefined && start.current !== null && Math.abs(start.current - x) > 45)
        shift(props, x < start.current ? 1 : -1);
      start.current = null;
    },
  };
  const art = <Cover album={chosen} large />;
  return href ? (
    <a {...handlers} href={href} aria-label={`Explore ${chosen.title} in the demo`}>
      {art}
    </a>
  ) : (
    <>
      <button
        {...handlers}
        type="button"
        aria-label={"Enlarge " + chosen.title}
        onClick={() => zoom.current?.showModal()}
      >
        {art}
      </button>
      <dialog ref={zoom} className="overlay" aria-label={chosen.title}>
        <div>
          <button
            type="button"
            aria-label="Close artwork"
            className="round"
            onClick={() => zoom.current?.close()}
          >
            <X className="ico" aria-hidden />
          </button>
          <button
            type="button"
            className="enlarged"
            aria-label="Return to Gatefold"
            onClick={() => zoom.current?.close()}
          >
            {art}
          </button>
        </div>
      </dialog>
    </>
  );
}

export function Demo({ initial, brand }: { initial: LandingAlbum; brand: ReactNode }) {
  const [chosen, select] = useState(initial);
  const [shelf, setShelf] = useState<(typeof shelves)[number]>(shelves[0]);
  const [mode, setMode] = useState("Gatefold");
  const [folded, toggle] = useState(false);
  const [years, toggleYears] = useState(false);
  const { items, name } = shelf;
  const selector = { chosen, select, items };
  function leaf(list: (typeof shelves)[number], phone = false) {
    return (
      <button
        type="button"
        key={list.name}
        className={phone ? "choice" : "leaf"}
        aria-pressed={list === shelf}
        onClick={() => {
          setShelf(list);
          select(list.items[0] ?? initial);
        }}
      >
        {!phone && <ListMusic className="ico" aria-hidden />}
        {list.name}
        {!phone && <span className="muted">{list.items.length}</span>}
      </button>
    );
  }
  return (
    <>
      <header className="mast demoTop">
        {brand}
        <h1 className="row quiet">
          Demo collection <span className="muted desktopOnly"> · Read only</span>
        </h1>
        <a className="secondary enter" href="/welcome">
          <X className="ico" aria-hidden />
          Exit demo
        </a>
      </header>
      <main className="workspace">
        <aside className="tree">
          <p className="kicker">Collection</p>
          <button
            type="button"
            className="branch"
            aria-expanded={!folded}
            onClick={() => toggle(!folded)}
          >
            {folded ? (
              <ChevronRight className="ico" aria-hidden />
            ) : (
              <ChevronDown className="ico" aria-hidden />
            )}
            <Folder className="ico" aria-hidden />
            Moods
          </button>
          {!folded && (
            <div className="branchBody">{shelves.slice(0, 3).map((list) => leaf(list))}</div>
          )}
          <button
            type="button"
            className="branch"
            aria-expanded={!years}
            onClick={() => toggleYears(!years)}
          >
            {years ? (
              <ChevronRight className="ico" aria-hidden />
            ) : (
              <ChevronDown className="ico" aria-hidden />
            )}
            <Folder className="ico" aria-hidden />
            Years
          </button>
          {!years && <div className="branchBody">{leaf(shelves[3])}</div>}
        </aside>
        <div className="work">
          <div className="row phoneShelf">{shelves.map((list) => leaf(list, true))}</div>
          <div className="demoBand">
            <Sky album={shelves[1].items[0]} />
            <div>
              <div className="row path">
                Collection <ChevronRight className="ico" aria-hidden />
                {shelf === shelves[3] ? "Years" : "Moods"}
              </div>
              <h2>{name}</h2>
              <span>
                {items.length} {items.length === 1 ? "album" : "albums"}
              </span>
            </div>
            <div className="row displayButtons">
              {(
                [
                  ["Grid", LayoutGrid],
                  ["List", Rows3],
                  ["Gatefold", GalleryHorizontalEnd],
                ] as const
              ).map(([m, Icon]) => (
                <button
                  type="button"
                  className="mode"
                  key={m}
                  aria-label={m}
                  title={m}
                  aria-pressed={mode === m}
                  onClick={() => setMode(m)}
                >
                  <Icon className="ico" aria-hidden />
                  <span>{m}</span>
                </button>
              ))}
            </div>
          </div>
          {mode === "Gatefold" ? (
            <div className="single">
              <div className="focused">
                <HeroCover {...selector} />
                <div className="metadata" aria-live="polite">
                  <div className="kicker">
                    {chosen.group} / {chosen.year}
                  </div>
                  <h2>{chosen.title}</h2>
                  <p>{chosen.artist}</p>
                  <SampleLinks key={chosen.id} album={chosen} />
                </div>
              </div>
              {items.length > 1 && (
                <div className="rail">
                  <AlbumRail {...selector} />
                </div>
              )}
            </div>
          ) : (
            <div className={mode === "Grid" ? "squares" : "listlines"}>
              {items.map((album) => (
                <button
                  type="button"
                  key={album.id}
                  className="entry"
                  aria-label={"Open " + album.title}
                  onClick={() => {
                    select(album);
                    setMode("Gatefold");
                  }}
                >
                  <Cover album={album} />
                  <span className="ident">
                    <strong>{album.title}</strong>
                    <span>{album.artist}</span>
                  </span>
                  <span className="muted number">{album.year}</span>
                  <span className="links muted">{album.services}</span>
                </button>
              ))}
            </div>
          )}
        </div>
      </main>
      <div className="row space demoEnd">
        <a className="inline" href="/welcome?page=tour">
          How it works <ArrowRight className="ico" aria-hidden />
        </a>
        <a className="inline" href="/welcome?page=features">
          Features <ArrowRight className="ico" aria-hidden />
        </a>
      </div>
    </>
  );
}
