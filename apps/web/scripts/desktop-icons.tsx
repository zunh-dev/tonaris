// Render the same alpha masks on both platforms. GPUI tints them with the current semantic color.
import {
  Activity,
  Copy,
  ArrowDownWideNarrow,
  ChevronDown,
  ChevronUp,
  ChevronLeft,
  ChevronRight,
  CircleAlert,
  CloudOff,
  Contact,
  Ellipsis,
  Expand,
  Image,
  Link2,
  Minimize2,
  Pencil,
  Share2,
  Folder,
  FolderOpen,
  History,
  Inbox,
  Library,
  ListMusic,
  MailOpen,
  Orbit,
  PanelLeft,
  PanelRight,
  Plus,
  Search,
  Settings,
  Shield,
  ShieldCheck,
  SlidersHorizontal,
  Trash2,
  Users,
  X,
  LayoutGrid,
  Rows3,
  GalleryHorizontal,
  Minus,
  Square,
} from "lucide-react";
import { renderToStaticMarkup } from "react-dom/server";

import { iconGlyphs } from "../src/features/collection/container-glyphs";

const tools = {
  Activity,
  Copy,
  ArrowDownWideNarrow,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  CircleAlert,
  CloudOff,
  Contact,
  Ellipsis,
  ChevronUp,
  Expand,
  Image,
  Link2,
  Minimize2,
  Pencil,
  Share2,
  folder: Folder,
  FolderOpen,
  History,
  Inbox,
  Library,
  list: ListMusic,
  MailOpen,
  Orbit,
  PanelLeft,
  PanelRight,
  Plus,
  Search,
  Settings,
  Shield,
  ShieldCheck,
  SlidersHorizontal,
  Trash2,
  Users,
  X,
  LayoutGrid,
  Rows3,
  GalleryHorizontal,
  Minus,
  Square,
};
const masks = Object.entries({ ...iconGlyphs, ...tools }).map(([key, Glyph]) => {
  const fill = key in iconGlyphs || Glyph === Folder || Glyph === FolderOpen || Glyph === ListMusic;
  const svg = renderToStaticMarkup(
    <Glyph strokeWidth={1.5} fill={fill ? "rgba(0,0,0,0.25)" : "none"} />,
  ).replace(/ (?:class|aria-hidden)="[^"]*"/g, "");
  return key + " " + svg;
});
const path = new URL("../../../native/crates/tonaris-desktop/assets/icons.txt", import.meta.url);
const body = masks.join("\n") + "\n";
if (process.argv.includes("--check")) {
  if ((await Bun.file(path).text()) !== body)
    throw new Error("Run bun apps/web/scripts/desktop-icons.tsx to refresh the desktop icons.");
} else await Bun.write(path, body);
