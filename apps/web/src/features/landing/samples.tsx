import type { ReactNode } from "react";

import type { LandingAlbum } from "./albums";
import { panorama, sleeve, thumbnail } from "./artwork";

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
      <img alt="" src={panorama(album.id)} />
    </div>
  );
}
export function Cover({
  album,
  size = "thumbnail",
}: {
  album: LandingAlbum;
  size?: "thumbnail" | "feature" | "sign-in";
}) {
  const featured = size === "feature";
  const pixels = size === "sign-in" ? 960 : 384;
  return (
    <img
      alt=""
      className="art"
      width={pixels}
      height={pixels}
      loading={featured ? "lazy" : undefined}
      srcSet={featured ? `${thumbnail(album.id)} 384w, ${sleeve(album.id)} 960w` : undefined}
      sizes={featured ? "284px" : undefined}
      src={size === "sign-in" ? sleeve(album.id) : thumbnail(album.id)}
    />
  );
}
