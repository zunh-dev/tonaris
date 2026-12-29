// Compile the desktop drawings once. GPUI tints the masks with the active semantic color.
import { containerIcons } from "@tonaris/domain";

const assets = new URL("../../../native/crates/tonaris-desktop/assets/", import.meta.url);
const source = await Bun.file(new URL("icon-paths.txt", assets)).text();
const controls = [
  "ArrowUpNarrowWide",
  "ArrowUp",
  "ArrowDown",
  "Keyboard",
  "CircleHelp",
  "MessageSquare",
  "FileText",
  "LogOut",
  "Save",
  "RotateCcw",
  "CloudCheck",
  "Check",
  "ChevronsUpDown",
  "ExternalLink",
  "MoveVertical",
  "Activity",
  "Copy",
  "ArrowDownWideNarrow",
  "ChevronDown",
  "ChevronLeft",
  "ChevronRight",
  "CircleAlert",
  "CloudOff",
  "Contact",
  "Disc3",
  "Ellipsis",
  "ChevronUp",
  "Expand",
  "Image",
  "Link2",
  "Minimize2",
  "Pencil",
  "Share2",
  "folder",
  "FolderOpen",
  "History",
  "Inbox",
  "Library",
  "list",
  "MailOpen",
  "Orbit",
  "PanelLeft",
  "PanelRight",
  "Plus",
  "Search",
  "Settings",
  "Shield",
  "ShieldCheck",
  "SlidersHorizontal",
  "Trash2",
  "Users",
  "X",
  "LayoutGrid",
  "Rows3",
  "GalleryHorizontal",
  "Minus",
  "Square",
];
const expected = new Set<string>([...containerIcons, ...controls]);

function num(value: number) {
  return String(Number(value.toFixed(4)));
}

function expand(path: string) {
  const d = path.replaceAll(
    /@([\d.]+),([\d.]+),([\d.]+)/g,
    (_match, x: string, y: string, r: string) => {
      const radius = Number(r);
      const arc = "a" + r + " " + r + " 0 1 1 ";
      return `M${num(Number(x) - radius)} ${y}${arc}${num(2 * radius)} 0${arc}${num(-2 * radius)} 0Z`;
    },
  );
  if (d && !/^M[MLHVCSQAZa0-9. ,-]+$/.test(d)) throw new Error("Invalid icon path " + path);
  return d;
}

const masks = [];
for (const line of source.trim().split("\n")) {
  if (line.startsWith("#") || !line) continue;
  const sep = line.indexOf(" ");
  const key = line.slice(0, sep);
  const [ink, solid, tint, extra] = line
    .slice(sep + 1)
    .split("|")
    .map(expand);
  if (!expected.delete(key) || extra !== undefined || (!ink && !solid))
    throw new Error("Check desktop drawing " + key);
  const svg = [
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24">',
    tint ? `<path opacity=".3" d="${tint}"/>` : "",
    ink
      ? `<path fill="none" stroke="black" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" d="${ink}"/>`
      : "",
    solid ? `<path d="${solid}"/>` : "",
    "</svg>",
  ];
  masks.push(key + " " + svg.join(""));
}
if (expected.size) throw new Error("Missing desktop drawings " + [...expected].join(", "));
const path = new URL("icons.txt", assets);
const body = masks.join("\n") + "\n";
if (process.argv.includes("--check")) {
  if ((await Bun.file(path).text()) !== body)
    throw new Error("Run bun apps/web/scripts/desktop-icons.tsx to refresh the desktop icons.");
} else await Bun.write(path, body);
