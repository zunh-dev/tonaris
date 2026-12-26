// Album artwork (DS-23): a fixed square that never shifts the layout. Missing or failed artwork shows a letter tile.
// During a page fade, wait to show the tile so a quick load doesn't flash the letter. A later image fades in over
// the tile in 150 ms (DS-17). A cached image shows at once (TON-159). Images come from the API's image proxy,
// never from the artwork's own host (TS-103). The album carries the server's signature of its URL. Decorative in rows and
// cards, where the title is beside it; "Cover of {title}" in the inspector. A faint light edge inside every cover
// keeps a dark one's outline on the dark theme, and covers in cards and the inspector cast a soft shadow (TON-167).

import { apiUrl } from "@/config";
import { useCallback, useState } from "react";

import { artworkPath, type Album } from "@tonaris/domain";
import { cn } from "@tonaris/ui/lib/utils";

import { artworkTile } from "./artwork-tile";

/** Where an album's artwork is shown from: the API's image proxy, once the server has signed its URL. */
export function artworkSrc(
  album: Pick<Album, "artworkUrl"> & { artworkSignature?: string | undefined },
): string | undefined {
  const { artworkUrl, artworkSignature } = album;
  if (!artworkUrl || !artworkSignature) return undefined;
  return `${apiUrl}${artworkPath(artworkUrl, artworkSignature)}`;
}

export function Artwork({
  title,
  src,
  label,
  className,
  letterClassName,
  eager = false,
  raised = false,
}: {
  title: string;
  /** The image proxy's URL for the artwork (`artworkSrc()`), if the album has artwork. */
  src?: string | undefined;
  /** What assistive technology calls it, as in the inspector; decorative without one. */
  label?: string;
  /** Its size, as classes: `size-7` in rows, `w-full` in cards. */
  className?: string;
  letterClassName?: string;
  /** Loaded at once, for artwork that is in view as it shows, as in the inspector; lazily otherwise. */
  eager?: boolean;
  /** Casts a soft shadow, as covers in cards and the inspector do (DS-16's exception). */
  raised?: boolean;
}) {
  const { letter, background, foreground } = artworkTile(title);
  // Painted through the DOM, not a style attribute, which the CSP refuses in server-rendered HTML such as a shared
  // link's page (TON-126). Until the page is live there, the tile is neutral.
  const paint = useCallback(
    (element: HTMLSpanElement | null) => {
      if (!element) return;
      element.style.background = background;
      element.style.color = foreground;
    },
    [background, foreground],
  );
  // By source, so replaced artwork loads afresh; without the fade when the browser already had it.
  const [loaded, setLoaded] = useState<{ src: string; fade: boolean }>();
  const [failed, setFailed] = useState<string>();
  // Checked as the image is attached, before its first paint.
  const loadedAlready = useCallback(
    (element: HTMLImageElement | null) => {
      if (src && element?.complete && element.naturalWidth > 0) setLoaded({ src, fade: false });
    },
    [src],
  );
  const shown = loaded?.src === src;
  const atOnce = shown && loaded?.fade === false;
  const hasImage = !!src && src !== failed;
  return (
    <span
      ref={paint}
      {...(label === undefined ? { "aria-hidden": true } : { role: "img", "aria-label": label })}
      data-slot="artwork"
      className={cn(
        "relative block aspect-square shrink-0 overflow-hidden rounded-sm bg-raised text-fg-secondary",
        hasImage && !shown && "in-data-page-fading:opacity-0",
        raised && "shadow-artwork",
        className,
      )}
    >
      <span
        aria-hidden
        className={cn(
          "absolute inset-0 flex items-center justify-center font-medium",
          letterClassName,
        )}
      >
        {letter}
      </span>
      {hasImage && (
        <img
          ref={loadedAlready}
          src={src}
          alt=""
          loading={eager ? "eager" : "lazy"}
          decoding="async"
          onLoad={() =>
            setLoaded((current) => (current?.src === src ? current : { src, fade: true }))
          }
          onError={() => setFailed(src)}
          className={cn(
            "absolute inset-0 size-full object-cover",
            !atOnce && "transition-opacity duration-150 ease-enter in-data-page-fading:duration-0",
            shown ? "opacity-100" : "opacity-0",
          )}
        />
      )}
      {/* Above the image: an inset ring on the box itself would paint under it. */}
      <span
        aria-hidden
        data-slot="artwork-edge"
        className="pointer-events-none absolute inset-0 rounded-[inherit] inset-ring inset-ring-artwork"
      />
    </span>
  );
}
