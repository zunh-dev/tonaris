import { ArrowUpRight } from "lucide-react";
import { useState, type ReactNode } from "react";

import { albums, albumById, type LandingAlbum } from "./albums";

export const samples = albums.toSorted((a, b) => a.year.localeCompare(b.year));
export const shelves = [
  { name: "Late night", items: samples },
  {
    name: "Slow mornings",
    items: [albumById("bluehour"), albumById("suns"), albumById("machines"), albumById("tide")],
  },
  { name: "On repeat", items: [albumById("radio"), albumById("bloom"), albumById("bus")] },
  { name: "2021", items: [albumById("field")] },
] as const;

export function SamplePage({ art, children }: { art: number; children: ReactNode }) {
  return (
    <div className="public-site">
      <div className="promo" data-palette={art}>
        {children}
      </div>
    </div>
  );
}
export function Sky({ album }: { album: LandingAlbum }) {
  return (
    <div className="sky" aria-hidden>
      <img alt="" data-art={samples.indexOf(album)} src={`/art/${album.id}-wide.webp`} />
    </div>
  );
}
export function Cover({ album, large = false }: { album: LandingAlbum; large?: boolean }) {
  return (
    <img
      key={album.id}
      alt=""
      className="art"
      width={large ? 1000 : 160}
      height={large ? 1000 : 160}
      src={`/art/${album.id}${large ? "" : "-small"}.webp`}
    />
  );
}
export function SampleLinks({ album }: { album: LandingAlbum }) {
  const [service, setService] = useState("");
  return (
    <>
      <div className="row wrap">
        {album.services.split(", ").map((name) => (
          <button
            type="button"
            className="secondary service"
            key={name}
            onClick={() => setService(name)}
          >
            {name}
            <ArrowUpRight className="ico" aria-hidden />
          </button>
        ))}
      </div>
      {service && (
        <output className="message">
          Your own albums open in {service}. This album is fictional.
        </output>
      )}
    </>
  );
}
