import { useHydrated } from "@tanstack/react-router";
import {
  ArrowDownWideNarrow,
  ChevronLeft,
  ChevronRight,
  Folder,
  GalleryHorizontalEnd,
  LayoutGrid,
  ListMusic,
  Moon,
  Rows3,
  Search,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { Wordmark } from "@tonaris/ui/components/logo";

import { albums, lateNight, lists, type LandingAlbum, type SampleList } from "./albums";
import { panorama, thumbnail } from "./artwork";
import { Cover } from "./samples";

const folders = [
  { name: "Moods", icon: Moon, color: "text-folder-amber" },
  { name: "Genres", icon: Folder, color: "text-folder-blue" },
  { name: "Decades", icon: Folder, color: "text-folder-teal" },
];
const layouts = { Grid: LayoutGrid, Rows: Rows3, Gatefold: GalleryHorizontalEnd };
type Browse = { list: SampleList; choose: (next: SampleList) => void };

function Library({ list, choose }: Browse) {
  const ready = useHydrated();
  return (
    <>
      <div className="sample-tree">
        <Wordmark />
        <div className="sample-owner">
          <span>R</span>Robin’s collection
        </div>
        <p>Collection</p>
        {folders.map(({ name, icon: Icon, color }) => (
          <details open key={name}>
            <summary>
              <ChevronRight aria-hidden />
              <Icon className={color} aria-hidden />
              {name}
            </summary>
            <div>
              {lists
                .filter((item) => item.folder === name)
                .map((item) => (
                  <button
                    type="button"
                    className={color}
                    disabled={!ready}
                    key={item.name}
                    aria-pressed={list === item}
                    onClick={() => choose(item)}
                  >
                    <ListMusic aria-hidden />
                    <span>{item.name}</span>
                    <small>{item.items.length}</small>
                  </button>
                ))}
            </div>
          </details>
        ))}
      </div>
      <label className="sample-picker">
        <ListMusic aria-hidden />
        <span className="sr-only">Sample list</span>
        <select
          disabled={!ready}
          value={list.name}
          onChange={(event) =>
            choose(lists.find((item) => item.name === event.target.value) ?? lateNight)
          }
        >
          {folders.map(({ name }) => (
            <optgroup label={name} key={name}>
              {lists
                .filter((item) => item.folder === name)
                .map((item) => (
                  <option key={item.name}>{item.name}</option>
                ))}
            </optgroup>
          ))}
        </select>
      </label>
    </>
  );
}

function ListDetails({
  list,
  select,
}: {
  list: SampleList;
  select: (a: LandingAlbum, trigger: HTMLButtonElement) => void;
}) {
  const { total, live, years, decades } = list.summary;
  const peak = Math.max(...decades.map((d) => d.count));
  return (
    <div className="sample-info sample-stats">
      <h3>
        <ListMusic aria-hidden /> List
      </h3>
      <div>
        <strong>{list.name}</strong>
        <p>{list.description}</p>
      </div>
      <dl>
        <div>
          <dt>Albums</dt>
          <dd>{total}</dd>
        </div>
        <div>
          <dt>Live</dt>
          <dd>{live}</dd>
        </div>
        <div>
          <dt>Years</dt>
          <dd>{years}</dd>
        </div>
      </dl>
      <div>
        <strong>Albums by decade</strong>
        <div className="sample-bars">
          {decades.map(({ start, count }) => (
            <div key={start}>
              {count}
              <svg aria-hidden width="16" height="46">
                <rect
                  x="1"
                  y={46 - (count / peak) * 46}
                  width="14"
                  height={(count / peak) * 46}
                  rx="2"
                  fill="currentColor"
                />
              </svg>
              <span>{String(start).slice(-2)}s</span>
            </div>
          ))}
        </div>
      </div>
      <div>
        <strong>From this list</strong>
        {list.items.slice(0, 2).map((item) => (
          <button type="button" key={item.id} onClick={(e) => select(item, e.currentTarget)}>
            <Cover album={item} />
            <span>
              <b>{item.title}</b>
              {item.artist}
            </span>
            <ChevronRight aria-hidden />
          </button>
        ))}
      </div>
    </div>
  );
}

function AlbumDetails({
  album,
  choose,
  close,
}: {
  album: LandingAlbum;
  choose: Browse["choose"];
  close: () => void;
}) {
  return (
    <div className="sample-info sample-detail">
      <h3>
        Album
        <button type="button" onClick={close} aria-label="Close album details">
          <X aria-hidden />
        </button>
      </h3>
      <div>
        <Cover album={album} />
        <h4>{album.title}</h4>
        <p>
          {album.artist} · {album.year} · {album.group}
        </p>
      </div>
      <div>
        <strong>Links</strong>
        <p>{album.services.join(" · ")}</p>
      </div>
      <div>
        <strong>Lists</strong>
        {lists
          .filter((item) => item.items.includes(album))
          .map((item) => (
            <button key={item.name} type="button" onClick={() => choose(item)}>
              <ListMusic aria-hidden />
              {item.name}
              <ChevronRight aria-hidden />
            </button>
          ))}
      </div>
    </div>
  );
}

function Gatefold({
  items,
  album,
  select,
}: {
  items: LandingAlbum[];
  album: LandingAlbum;
  select: (album: LandingAlbum) => void;
}) {
  const index = items.indexOf(album);
  const back = items[index - 1] ?? items.at(-1);
  const next = items[index + 1] ?? items[0];
  return (
    <div className="sample-gate">
      <div className="sample-wash" aria-hidden>
        <Cover album={album} />
      </div>
      <div>
        {/* Keep the warmed thumbnail visible while a sharper sleeve arrives. */}
        <span className="sample-sleeve" key={album.id}>
          <Cover album={album} />
          <Cover album={album} size="feature" />
        </span>
        <div aria-live="polite">
          <small>
            {album.year} · {album.group}
          </small>
          <h3>{album.title}</h3>
          <p>{album.artist}</p>
          <small>{album.services.join(" · ")}</small>
          <div>
            <button type="button" aria-label="Previous album" onClick={() => back && select(back)}>
              <ChevronLeft aria-hidden />
            </button>
            {index + 1} / {items.length}
            <button type="button" aria-label="Next album" onClick={() => next && select(next)}>
              <ChevronRight aria-hidden />
            </button>
          </div>
        </div>
      </div>
      <fieldset aria-label="Choose an album">
        {items.map((a) => (
          <button
            type="button"
            key={a.id}
            aria-pressed={a === album}
            aria-label={a.title}
            title={a.title}
            onClick={() => select(a)}
          >
            <Cover album={a} />
          </button>
        ))}
      </fieldset>
    </div>
  );
}

export function Demo() {
  const ready = useHydrated();
  const [list, setList] = useState(lateNight);
  const [layout, setLayout] = useState("Grid");
  const [selected, select] = useState<LandingAlbum>();
  const [query, search] = useState("");
  const [byYear, sort] = useState(false);
  const detail = useRef<HTMLElement>(null);
  const previous = useRef<HTMLButtonElement | null>(null);
  useEffect(() => {
    // Warm the grid and list headers. Let the browser request larger sleeves only where needed.
    const sources = new Set([
      ...albums.map((item) => thumbnail(item.id)),
      ...lists.map((item) => panorama(item.header)),
    ]);
    for (const src of sources) {
      const img = new Image();
      img.fetchPriority = "low";
      img.src = src;
    }
  }, []);
  const choose = (item: SampleList) => {
    setList(item);
    search("");
    select(undefined);
  };
  const inspect = (item: LandingAlbum, trigger: HTMLButtonElement) => {
    previous.current = trigger;
    select(item);
    requestAnimationFrame(() => detail.current?.focus({ preventScroll: true }));
  };
  const close = () => {
    select(undefined);
    requestAnimationFrame(() => {
      const target = previous.current?.isConnected
        ? previous.current
        : document.querySelector<HTMLButtonElement>(".sample [aria-label=Grid]");
      target?.focus({ preventScroll: true });
    });
  };
  const term = query.trim().toLowerCase();
  const filtered = list.items.filter((a) =>
    (a.title + " " + a.artist).toLowerCase().includes(term),
  );
  const items = byYear ? filtered.toSorted((a, b) => a.year - b.year) : filtered;
  const focus = selected ?? items[0];
  const showing = layout !== "Gatefold" && selected;
  return (
    // Escape closes the preview inspector from any of its controls or the selected card.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <section
      id="collection"
      className="sample"
      aria-label="Sample collection"
      onKeyDown={(event) => {
        if (event.key === "Escape" && showing) close();
      }}
    >
      <Library list={list} choose={choose} />
      <div className="sample-main" data-layout={layout}>
        <div className="sample-landscape">
          <img alt="" src={panorama(list.header)} />
          <span>
            Collection <ChevronRight aria-hidden /> {list.folder}
          </span>
          <h2>{list.name}</h2>
          <p>
            {list.items.length} albums <i /> {list.summary.years}
          </p>
        </div>
        <div className="sample-tools">
          <label>
            <Search aria-hidden />
            <input
              type="search"
              disabled={!ready}
              placeholder="Search list"
              aria-label="Search list"
              value={query}
              onChange={(e) => {
                search(e.target.value);
                select(undefined);
              }}
            />
          </label>
          <button
            type="button"
            disabled={!ready}
            aria-pressed={byYear}
            aria-label="Sort by year"
            title="Sort by year"
            onClick={() => sort(!byYear)}
          >
            <ArrowDownWideNarrow aria-hidden />
            <span>Year</span>
          </button>
          <fieldset disabled={!ready} aria-label="Layout">
            {Object.entries(layouts).map(([name, Icon]) => (
              <button
                type="button"
                key={name}
                aria-label={name}
                title={name}
                aria-pressed={layout === name}
                onClick={() => {
                  setLayout(name);
                  if (name !== "Gatefold") select(undefined);
                }}
              >
                <Icon aria-hidden />
                <span>{name}</span>
              </button>
            ))}
          </fieldset>
        </div>
        <div className="sample-scroll" key={list.name + layout + query + String(byYear)}>
          {!focus ? (
            <output>No albums found in {list.name}.</output>
          ) : layout === "Gatefold" ? (
            <Gatefold album={focus} items={items} select={select} />
          ) : (
            <fieldset
              disabled={!ready}
              className={layout === "Grid" ? "sample-grid" : "sample-rows"}
              aria-label="Sample albums"
            >
              {items.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  aria-pressed={item === selected}
                  onClick={(event) => {
                    if (item === selected) {
                      close();
                      return;
                    }
                    inspect(item, event.currentTarget);
                  }}
                >
                  <Cover album={item} />
                  <b>{item.title}</b>
                  <span>{item.artist}</span>
                  <small>
                    {item.year} · {item.services[0]}
                  </small>
                </button>
              ))}
            </fieldset>
          )}
        </div>
      </div>
      {showing ? (
        <section className="sample-inspector" ref={detail} tabIndex={-1} aria-label="Album details">
          <AlbumDetails album={showing} close={close} choose={choose} />
        </section>
      ) : (
        <ListDetails
          list={list}
          select={(item, trigger) => {
            search("");
            inspect(item, trigger);
          }}
        />
      )}
    </section>
  );
}
