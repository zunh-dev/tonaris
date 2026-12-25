import type { AlbumId } from "./albums";

export function thumbnail(id: AlbumId) {
  return `/art/sleeves/${id}-small.webp`;
}

export function sleeve(id: AlbumId) {
  return `/art/sleeves/${id}.webp`;
}

export function panorama(id: AlbumId) {
  return `/art/sleeves/${id}-wide.webp`;
}
