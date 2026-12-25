import { mapLists } from "@/common/device";
import { useNarrowScreen } from "@/common/media";
import { PageHeader, toCollection } from "@/common/page-header";
import { count } from "@/common/words";
import { Link, useLocation, useNavigate } from "@tanstack/react-router";
import { Maximize, Minus, Plus, Search, ChevronLeft, ChevronRight } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { latinKey, searchText, searchTier, type Account } from "@tonaris/domain";
import { Button } from "@tonaris/ui/components/button";
import { Input } from "@tonaris/ui/components/input";
import { Switch } from "@tonaris/ui/components/switch";
import { cn } from "@tonaris/ui/lib/utils";

import { effectiveColor, iconColorClass, tintedChip } from "./container-palette";
import { useOwnCollectionData } from "./data";
import { ContainerIcon } from "./icons";
import { useCamera } from "./map-camera";
import {
  arrange,
  mapScope,
  overview,
  plot,
  project,
  type Branch,
  type MapLink,
} from "./map-layout";
import { MapCenter, mapLink, MapPath } from "./map-navigation";
import { MapTransition } from "./map-transition";

function pathOf(b: Branch) {
  const parts = [b.item.name];
  for (let p = b.parent; p; p = p.parent) parts.unshift(p.item.name);
  return parts.join(" / ");
}

function family(active: Branch) {
  const highlighted = new Set<Branch>();
  for (let p = active.parent; p; p = p.parent) highlighted.add(p);
  function visit(b: Branch) {
    highlighted.add(b);
    b.children.forEach(visit);
  }
  visit(active);
  return highlighted;
}

function totals(folders: number, lists: number) {
  return count(folders, "folder", "folders") + " · " + count(lists, "list", "lists");
}

const iconButton = { variant: "ghost", size: "icon", className: "max-md:size-11" } as const;

function Find({
  branches,
  locate,
  showLists,
}: {
  branches: Branch[];
  locate: (b: Branch) => void;
  showLists: boolean;
}) {
  const [query, setQuery] = useState("");
  const [page, setPage] = useState(0);
  const [open, setOpen] = useState(false);
  const needle = latinKey(query);
  const names = useMemo(() => branches.map((b) => searchText(b.item.name)), [branches]);
  const matches = useMemo(
    () => (needle ? branches.filter((_, i) => searchTier(needle, names[i]!) !== undefined) : []),
    [branches, names, needle],
  );
  const start = Math.min(page * 4, 4 * Math.max(0, Math.ceil(matches.length / 4) - 1));
  function choose(b: Branch) {
    setOpen(false);
    locate(b);
  }
  return (
    <search
      className="max-w-60 min-w-0 flex-1 max-[480px]:max-w-none max-[480px]:flex-[1_0_100%]"
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false);
      }}
    >
      <div className="relative">
        <Search
          aria-hidden
          className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-fg-tertiary"
        />
        <Input
          aria-label="Find on map"
          type="search"
          placeholder="Find on map"
          className="pl-8"
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setPage(0);
            setOpen(true);
          }}
          onFocus={() => setOpen(true)}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              setOpen(false);
              setQuery("");
              e.stopPropagation();
            }
            if (!e.nativeEvent.isComposing && e.key === "Enter" && matches[start]) {
              e.preventDefault();
              choose(matches[start]);
            }
          }}
        />
      </div>
      {open && needle && (
        <div className="absolute top-full left-0 z-10 mt-1 w-80 max-w-[85vw] rounded-lg bg-frosted p-1 shadow-floating backdrop-blur-xl backdrop-saturate-150">
          {!matches.length && (
            <output className="block p-2 text-fg-secondary">
              {showLists
                ? "No folders or lists found."
                : "No folders found. Turn on Show lists to search lists."}
            </output>
          )}
          {matches.slice(start, start + 4).map((b) => (
            <button
              type="button"
              className="flex min-h-7 w-full items-center gap-2 rounded-md px-2 text-left text-fg-primary focus-ring-inset hover:bg-hover max-md:min-h-11"
              key={b.item.id}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => choose(b)}
            >
              <ContainerIcon {...b.item} color={b.color} />
              <span dir="rtl" className="truncate">
                <bdi>{pathOf(b)}</bdi>
              </span>
            </button>
          ))}
          {matches.length > 4 && (
            <div className="flex items-center justify-between p-1 text-fg-secondary">
              <Button
                {...iconButton}
                aria-label="Previous results"
                disabled={start === 0}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => setPage(start / 4 - 1)}
              >
                <ChevronLeft />
              </Button>
              <output>
                {start + 1}–{Math.min(start + 4, matches.length)} of {matches.length}
              </output>
              <Button
                {...iconButton}
                aria-label="Next results"
                disabled={start + 4 >= matches.length}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => setPage(start / 4 + 1)}
              >
                <ChevronRight />
              </Button>
            </div>
          )}
        </div>
      )}
    </search>
  );
}

function Destination({
  mark,
  active,
  dim,
  onHighlight,
  onFocusChange,
}: {
  mark: MapLink;
  active: boolean;
  dim: boolean;
  onHighlight: (id?: string) => void;
  onFocusChange: (id?: string) => void;
}) {
  const { branch: b, box, compact } = mark;
  const { item, color } = b;
  const folder = item.kind === "folder";
  const path = pathOf(b);
  return (
    <Link
      {...(folder ? mapLink(item.id) : { to: "/l/$listId" as const, params: { listId: item.id } })}
      draggable={false}
      title={path}
      aria-label={path + ", " + item.kind}
      data-map-id={item.id}
      onMouseEnter={() => onHighlight(item.id)}
      onMouseLeave={() => onHighlight()}
      onFocus={() => {
        onHighlight();
        onFocusChange(item.id);
      }}
      onBlur={() => onFocusChange()}
      className={cn(
        "map-link absolute flex items-center rounded-full focus-ring outline-none",
        compact || folder ? "justify-center" : b.x < 0 && "flex-row-reverse",
        dim && "map-dim",
        active && "map-active",
      )}
      style={{ ...box, animationDelay: Math.min(b.depth, 4) * 85 + "ms" }}
    >
      {folder ? (
        <span
          className={cn(
            "flex h-7.5 max-w-full items-center gap-1.5 rounded-full border px-2 font-medium text-fg-primary",
            compact ? "size-7.5 justify-center px-0" : b.depth > 1 && "h-7 text-small",
            tintedChip(color),
          )}
        >
          <ContainerIcon kind={item.kind} color={color} icon={item.icon} />
          {!compact && <bdi className="truncate">{item.name}</bdi>}
        </span>
      ) : (
        <>
          <span className={cn("grid size-7.5 shrink-0 place-items-center", iconColorClass[color])}>
            {item.icon ? (
              <ContainerIcon kind={item.kind} color={color} icon={item.icon} />
            ) : (
              <span aria-hidden className="map-vinyl" />
            )}
          </span>
          {!compact && <bdi className="truncate text-small text-fg-secondary">{item.name}</bdi>}
        </>
      )}
    </Link>
  );
}

function textMeasure(phone: boolean) {
  const ctx = document.createElement("canvas").getContext("2d")!;
  ctx.font = `500 ${phone ? 15 : 13}px ${getComputedStyle(document.body).fontFamily}`;
  return (name: string) => ctx.measureText(name).width;
}

export function CollectionMap({ account, folderId }: { account: Account; folderId?: string }) {
  const { tree, current } = useOwnCollectionData();
  const navigate = useNavigate();
  const scope = useMemo(() => mapScope(tree, folderId), [tree, folderId]);
  const missing = !!folderId && !scope.center;
  useEffect(() => {
    if (current && missing) void navigate({ to: "/map", replace: true, resetScroll: false });
  }, [current, missing, navigate]);
  // The first browser copy may predate a folder created on another device (TS-24).
  if (missing) return <PageHeader title="Collection map" path={[toCollection]} />;
  return <MapView account={account} scope={scope} />;
}

function MapView({ account, scope }: { account: Account; scope: ReturnType<typeof mapScope> }) {
  const { tree, ready, counts } = useOwnCollectionData();
  const phone = useNarrowScreen();
  const fromMap = useLocation({ select: (location) => location.state.fromMap });
  const { center, path: trail, roots, automatic } = scope;
  const empty = ready && !roots.length;
  const color = center ? effectiveColor(center, tree.byId) : null;
  const [preference, setShowLists] = useState(() => mapLists.read(account.id));
  const showLists = preference || automatic;
  const { bounds, surface, camera, setCamera, zoomBy, opening } = useCamera(
    account.id + ":" + scope.id + (empty ? ":empty" : showLists ? ":all" : ":folders"),
    center?.id,
    empty,
  );
  const [hovered, setHovered] = useState<string>();
  const [focused, setFocused] = useState<string>();
  const highlight = hovered ?? focused;
  const [result, setResult] = useState<{ id: string }>();
  const branches = useMemo(
    () => arrange(tree, { phone, showLists, roots, color }),
    [tree, phone, showLists, roots, color],
  );
  const measure = useMemo(() => textMeasure(phone), [phone]);
  const { zoom, target } = camera;
  const layout = useMemo(
    () => plot(branches, zoom, target, bounds, phone, measure),
    [branches, zoom, target, bounds, phone, measure],
  );
  const { marks, origin, links } = useMemo(() => project(layout, camera), [layout, camera]);
  const active = links.find((m) => m.branch.item.id === highlight)?.branch;
  const lit = active && family(active);
  const folders = useMemo(
    () => branches.filter((b) => b.item.kind === "folder").length,
    [branches],
  );
  const lists = useMemo(
    () =>
      roots.filter((item) => item.kind === "list").length +
      branches.reduce((sum, b) => sum + (b.parent ? 0 : b.lists), 0),
    [roots, branches],
  );
  const listsOnly = ready && !empty && !branches.length;
  function changeLists(on: boolean) {
    mapLists.write(account.id, on);
    setShowLists(on);
    setHovered(undefined);
    setFocused(undefined);
    setCamera(overview);
  }
  useEffect(() => {
    if (!result) return;
    surface.current
      ?.querySelector<HTMLAnchorElement>(`[data-current-map] [data-map-id="${result.id}"]`)
      ?.focus({ preventScroll: true });
  }, [result, surface]);

  function locate(b: Branch) {
    setCamera({
      x: b.x,
      y: b.y,
      zoom: Math.max(2, 104 / Math.hypot(b.x * bounds.rx, b.y * bounds.ry)),
      target: b.item.id,
    });
    setResult({ id: b.item.id });
  }

  return (
    <>
      <PageHeader
        title="Collection map"
        path={
          center ? [{ label: "Collection map", to: "/map", useHistory: fromMap }] : [toCollection]
        }
      />
      <div className="flex min-h-0 flex-1 flex-col bg-app">
        {center && <MapPath key={center.id} account={account} path={trail} />}
        {!empty && (
          <div className="relative mx-4 flex flex-wrap items-center gap-x-4 gap-y-1 pt-3 max-md:mx-3 max-md:pt-2">
            <Find key={scope.id} branches={branches} locate={locate} showLists={showLists} />
            <label
              htmlFor="map-show-lists"

              className="flex items-center gap-2 text-small font-medium text-fg-secondary max-md:min-h-11"
            >
              <span>
                Show lists
                {automatic && (
                  <span id="map-auto" className="block text-small font-normal text-fg-secondary">
                    Automatic
                  </span>
                )}
              </span>
              <Switch
                aria-label="Show lists"
                aria-describedby={automatic ? "map-auto" : undefined}
                id="map-show-lists"
                disabled={automatic}
                checked={showLists}
                onCheckedChange={changeLists}
              />
            </label>
            <div className="ml-auto flex items-center gap-0.5 rounded-lg border border-subtle bg-panel p-0.5">
              <Button
                {...iconButton}
                aria-label="Zoom out"
                title="Zoom out"
                disabled={camera.zoom === 1}
                onClick={() => zoomBy(1 / 1.5)}
              >
                <Minus />
              </Button>
              <Button
                {...iconButton}
                aria-label="Zoom in"
                title="Zoom in"
                disabled={camera.zoom >= 8192}
                onClick={() => zoomBy(1.5)}
              >
                <Plus />
              </Button>
              <Button
                {...iconButton}
                aria-label="Fit map"
                title="Fit map"
                onClick={() => setCamera(overview)}
              >
                <Maximize />
              </Button>
            </div>
          </div>
        )}
        <div
          ref={surface}
          data-opening={opening || undefined}
          className="map-surface relative min-h-0 flex-1 cursor-grab touch-none overflow-clip select-none active:cursor-grabbing"
        >
          {bounds.width > 0 && (
            <MapTransition scope={scope.id} camera={camera} height={bounds.height}>
              <svg
                className="pointer-events-none absolute inset-0 size-full"
                fill="none"
                aria-hidden
              >
                <g
                  className="text-fg-tertiary"
                  stroke="currentColor"
                  opacity=".16"
                  strokeDasharray="1 6"
                >
                  {[0.46, 0.73, 1].map((r) => (
                    <ellipse
                      key={r}
                      cx={origin.x}
                      cy={origin.y}
                      rx={bounds.rx * r * camera.zoom}
                      ry={bounds.ry * r * camera.zoom}
                    />
                  ))}
                </g>
                <g stroke="currentColor" className="text-accent-fill" opacity=".07">
                  {[37, 40, 43, 46, 49, 52, 55, 58].map((r) => (
                    <circle key={r} cx={origin.x} cy={origin.y} r={r} />
                  ))}
                </g>
                <g transform={`translate(${origin.x} ${origin.y})`}>
                  {marks.map(({ branch: b, path, labeled, strength }) => (
                    <g
                      key={b.item.id}
                      className={cn(
                        "map-branch",
                        iconColorClass[b.color],
                        lit && !lit.has(b) && "map-dim",
                      )}
                    >
                      <path
                        d={path}
                        pathLength={1}
                        stroke="currentColor"
                        strokeLinecap="round"
                        strokeWidth={b.depth === 1 ? 1.7 : 1.2}
                        opacity={strength * (lit?.has(b) ? 1 : labeled ? 0.68 : 0.22)}
                        style={{ animationDelay: Math.min(b.depth - 1, 3) * 95 + "ms" }}
                      />
                    </g>
                  ))}
                </g>
              </svg>
              {origin.x >= 32 &&
                origin.y >= 32 &&
                origin.x <= bounds.width - 32 &&
                origin.y <= bounds.height - 32 && (
                  <MapCenter account={account} scope={scope} origin={origin} color={color} />
                )}
              {links.map((mark) => (
                <Destination
                  key={mark.branch.item.id}
                  mark={mark}
                  active={mark.branch === active}
                  dim={!!lit && !lit.has(mark.branch)}
                  onHighlight={setHovered}
                  onFocusChange={setFocused}
                />
              ))}
            </MapTransition>
          )}
        </div>
        <div className="flex min-h-12 shrink-0 items-center justify-between gap-x-3 border-t border-subtle bg-panel px-4 py-2 text-small text-fg-secondary">
          {empty ? (
            <span>
              {center
                ? "This folder is empty."
                : phone
                  ? "Make a folder or list on a computer to see it here."
                  : "Use + beside Collection to make your first folder or list."}
            </span>
          ) : (
            ready && (
              <>
                {active ? (
                  <span
                    dir="rtl"
                    className="min-w-0 truncate font-medium text-fg-primary"
                    title={pathOf(active)}
                  >
                    <bdi>{pathOf(active)}</bdi>
                  </span>
                ) : center ? (
                  <span>Select the center to open this folder.</span>
                ) : listsOnly ? (
                  <span>Turn on Show lists to see your lists.</span>
                ) : (
                  <span className="truncate">
                    {phone ? "Drag to pan · Pinch to zoom" : "Drag to pan · Scroll to zoom"}
                  </span>
                )}
                <span className="shrink-0 tabular-nums">
                  {active
                    ? active.item.kind === "folder"
                      ? totals(active.folders, active.lists)
                      : count(counts.get(active.item.id) ?? 0, "album", "albums")
                    : totals(folders, lists)}
                </span>
              </>
            )
          )}
        </div>
      </div>
    </>
  );
}
