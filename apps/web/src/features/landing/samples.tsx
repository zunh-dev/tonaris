import type { ReactNode } from "react";

import type { LandingAlbum } from "./albums";

export function SamplePage({ children }: { children: ReactNode }) {
  return (
    <div className="public-site">
      <div className="promo">{children}</div>
    </div>
  );
}
export function Sky({ album }: { album: LandingAlbum }) {
  return (
    <div className="sky" aria-hidden>
      <img alt="" src={`/art/${album.id}-wide.webp`} />
    </div>
  );
}
export function Cover({ album, large = false }: { album: LandingAlbum; large?: boolean }) {
  return (
    <img
      alt=""
      className="art"
      width={large ? 1000 : 320}
      height={large ? 1000 : 320}
      src={`/art/${album.id}${large ? "" : "-small"}.webp`}
    />
  );
}
