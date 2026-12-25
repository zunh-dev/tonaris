import { pageScroll } from "@/common/page-scroll";
import { Avatar } from "@/features/account/avatar";
import { Link } from "@tanstack/react-router";
import { ChevronRight } from "lucide-react";
import { useLayoutEffect, useRef } from "react";

import type { Account, Container, ContainerColor } from "@tonaris/domain";

import { tintedChip } from "./container-palette";
import { ContainerIcon } from "./icons";
import type { mapScope } from "./map-layout";
import { ContainerLink } from "./place";

// A phone's Back button can follow history after a map link. A direct visit has no previous map.
declare module "@tanstack/react-router" {
  interface HistoryState {
    fromMap?: boolean;
  }
}

export function mapLink(folder?: string) {
  return { to: "/map" as const, search: { folder }, resetScroll: false, state: { fromMap: true } };
}

export function MapPath({ account, path }: { account: Account; path: Container[] }) {
  const trail = useRef<HTMLDivElement>(null);
  const current = path.at(-1)!;
  useLayoutEffect(() => {
    const row = trail.current!;
    row.scrollLeft = row.scrollWidth;
  }, []);
  return (
    <nav
      aria-label="Map path"
      className="mx-4 mt-2 flex min-w-0 items-center text-small max-md:mx-3 max-md:mt-0"
    >
      <Link
        {...mapLink()}
        aria-label="Whole collection map"
        title="Whole collection map"
        className="flex shrink-0 items-center gap-2 rounded-md py-1 pr-1 text-fg-secondary focus-ring hover:text-fg-primary max-md:size-11"
      >
        <Avatar
          name={account.displayName ?? account.email}
          hue={account.avatarHue}
          className="size-6 text-small text-fg-on-artwork"
        />
        <bdi className="max-w-40 truncate max-md:hidden">{account.displayName ?? "Collection"}</bdi>
      </Link>
      <div
        {...pageScroll("breadcrumbs")}
        ref={trail}
        className="flex min-w-0 items-center overflow-x-auto"
      >
        {path.map((item) => (
          <div className="flex shrink-0 items-center" key={item.id}>
            <ChevronRight className="mx-1 size-3.5 text-fg-tertiary" aria-hidden />
            {item === current ? (
              <bdi
                aria-current="page"
                className="max-w-[52vw] truncate px-1.5 font-medium text-fg-primary"
                title={item.name}
              >
                {item.name}
              </bdi>
            ) : (
              <Link
                {...mapLink(item.id)}
                title={item.name}
                className="flex max-w-48 items-center rounded-md px-1.5 py-1 text-fg-secondary focus-ring-inset hover:bg-hover hover:text-fg-primary max-md:min-h-11 max-md:min-w-11"
              >
                <bdi className="truncate">{item.name}</bdi>
              </Link>
            )}
          </div>
        ))}
      </div>
    </nav>
  );
}

export function MapCenter({
  account,
  scope,
  color,
  origin,
}: {
  account: Account;
  scope: ReturnType<typeof mapScope>;
  color: ContainerColor | null;
  origin: { x: number; y: number };
}) {
  const { center } = scope;
  const props = {
    draggable: false,
    "data-map-id": scope.id,
    "data-center": true,
    className:
      "absolute grid size-16 place-items-center rounded-full border border-strong bg-app focus-ring outline-none hover:border-fg-primary",
    style: { left: origin.x - 32, top: origin.y - 32 },
  };
  if (center) {
    const label = "Open folder " + center.name;
    return (
      <ContainerLink {...props} container={center} title={label} aria-label={label}>
        <span
          className={
            "grid size-14 place-items-center rounded-full border " + tintedChip(color ?? "blue")
          }
        >
          <ContainerIcon {...center} color={color ?? "blue"} className="size-7" />
        </span>
      </ContainerLink>
    );
  }
  return (
    <Link {...props} to="/c" title="Collection" aria-label="Collection">
      <Avatar
        name={account.displayName ?? account.email}
        hue={account.avatarHue}
        className="size-14 text-title text-fg-on-artwork"
      />
    </Link>
  );
}
