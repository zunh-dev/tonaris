// The map uses the same sibling order as the tree. The layout lives on a unit disk so resizing,
// panning and zooming never reshuffle the branches (FR-04.5).
import { pathOf, type Container, type ContainerColor } from "@tonaris/domain";

import type { Tree } from "./tree";

type Point = { x: number; y: number };
export type Camera = Point & { zoom: number; target?: string };
export const overview: Camera = { x: 0, y: 0, zoom: 1 };

export type Branch = Point & {
  item: Container;
  parent: Branch | null;
  color: ContainerColor;
  depth: number;
  folders: number;
  lists: number;
  leaves: number;
  angle: number;
  children: Branch[];
};
const palette: ContainerColor[] = [
  "blue",
  "orange",
  "green",
  "violet",
  "red",
  "teal",
  "amber",
  "pink",
];

// Only a centered folder can reveal its lists automatically. Keep the saved switch separate.
export function mapScope(tree: Tree, folderId?: string) {
  const match = folderId ? tree.byId.get(folderId) : undefined;
  const center = match?.kind === "folder" ? match : undefined;
  const path = center ? pathOf(tree.walks, center.id) : [];
  const roots = center ? (tree.children.get(center.id) ?? []) : tree.roots;
  const automatic = !!center && roots.length > 0 && roots.every((item) => item.kind === "list");
  return { id: center?.id ?? "collection", center, path, roots, automatic };
}

export function arrange(
  tree: Tree,
  {
    phone = false,
    showLists = false,
    roots: items = tree.roots,
    color,
  }: {
    phone?: boolean;
    showLists?: boolean;
    roots?: Container[];
    color?: ContainerColor | null;
  } = {},
) {
  const branches: Branch[] = [];
  let levels = 1;
  function collect(item: Container, parent: Branch | null, inherited: ContainerColor): Branch {
    const depth = (parent?.depth ?? 0) + 1;
    levels = Math.max(levels, depth);
    const branch: Branch = {
      item,
      parent,
      depth,
      color: item.color ?? inherited,
      x: 0,
      y: 0,
      angle: 0,
      folders: 0,
      lists: 0,
      leaves: 0,
      children: [],
    };
    branches.push(branch);
    for (const child of tree.children.get(item.id) ?? []) {
      // Hidden lists count towards the folder total, but take no space in the fan.
      if (child.kind === "list") {
        branch.lists++;
        if (!showLists) continue;
      }
      const next = collect(child, branch, branch.color);
      branch.children.push(next);
      branch.lists += next.lists;
      branch.folders += next.folders + Number(child.kind === "folder");
      branch.leaves += next.leaves;
    }
    branch.leaves ||= 1;
    return branch;
  }
  const roots: Branch[] = [];
  for (const item of items) {
    if (showLists || item.kind === "folder")
      roots.push(collect(item, null, color ?? palette[roots.length % palette.length]!));
  }
  // Give every root a base share of the circle. Distribute the rest by the number of tips in
  // its fan. Inside the fan, contiguous ranges of tips keep cousins from crossing each other.
  function spread(siblings: Branch[], center: number, arc: number, top: boolean) {
    const total = siblings.reduce((sum, b) => sum + b.leaves, 0);
    const span = (b: Branch) =>
      arc * (top ? (1 / siblings.length + b.leaves / total) / 2 : b.leaves / total);
    // Give a single path (or two opposite ones) the phone's longer dimension.
    const rotation = phone && siblings.length <= 2 ? -Math.PI / 2 : 0;
    let start = top ? rotation - span(siblings[0]!) / 2 : center - arc / 2;
    for (const branch of siblings) {
      const width = span(branch);
      const angle = start + width / 2;
      const radius =
        levels === 1
          ? 0.86
          : branch.item.kind === "list" ||
              (!showLists && branch.depth > 1 && branch.children.length === 0)
            ? 1
            : 0.46 + (0.54 * (branch.depth - 1)) / (levels - 1);
      branch.angle = angle;
      // Give the inner ring extra horizontal space on phones so its names clear the avatar.
      const horizontal = phone && levels > 1 ? 1 - (1 - radius) * 0.46 : radius;
      branch.x = Math.cos(angle) * horizontal;
      branch.y = Math.sin(angle) * radius;
      if (branch.children.length)
        spread(branch.children, angle, Math.min(width, Math.PI * 0.86), false);
      start += width;
    }
  }
  if (roots.length) spread(roots, 0, Math.PI * 2, true);
  return branches.toSorted((a, b) => a.depth - b.depth);
}

export function frame(width: number, height: number) {
  return {
    width,
    height,
    rx: Math.max(46, width / 2 - Math.min(104, width * (width < 520 ? 0.14 : 0.18))),
    ry: Math.max(46, height / 2 - 36),
  };
}
export type Frame = ReturnType<typeof frame>;

type Box = { left: number; top: number; width: number; height: number };
type Mark = Point & {
  branch: Branch;
  curve: ReturnType<typeof curve>;
  box?: Box;
  compact: boolean;
  background: boolean;
};

// Test only nearby boxes. A folder with ten thousand lists can occupy one ring.
function occupancy() {
  const cells = new Map<number, Box[]>();
  function reserve(box: Box) {
    const keys: number[] = [];
    for (
      let i = Math.floor((box.left - 3) / 64);
      i <= Math.floor((box.left + box.width + 3) / 64);
      i++
    ) {
      for (
        let j = Math.floor((box.top - 3) / 64);
        j <= Math.floor((box.top + box.height + 3) / 64);
        j++
      ) {
        const key = i * 65536 + j;
        const taken = cells.get(key);
        if (
          taken?.some(
            (b) =>
              box.left < b.left + b.width + 3 &&
              b.left < box.left + box.width + 3 &&
              box.top < b.top + b.height + 3 &&
              b.top < box.top + box.height + 3,
          )
        )
          return false;
        keys.push(key);
      }
    }
    for (const key of keys) {
      const taken = cells.get(key);
      if (taken) taken.push(box);
      else cells.set(key, [box]);
    }
    return true;
  }
  return reserve;
}

function curve(a: Point, b: Point, branch: Branch) {
  const length = Math.hypot(b.x - a.x, b.y - a.y) * 0.34;
  const from = branch.parent?.angle ?? branch.angle;
  const to = branch.angle;
  const x1 = a.x + Math.cos(from) * length;
  const y1 = a.y + Math.sin(from) * length;
  const x2 = b.x - Math.cos(to) * length;
  const y2 = b.y - Math.sin(to) * length;
  // A curve can bow into the viewport while both endpoints are outside.
  return {
    path: `M${a.x} ${a.y} C${x1} ${y1} ${x2} ${y2} ${b.x} ${b.y}`,
    left: Math.min(a.x, b.x, x1, x2),
    right: Math.max(a.x, b.x, x1, x2),
    top: Math.min(a.y, b.y, y1, y2),
    bottom: Math.max(a.y, b.y, y1, y2),
  };
}

// Sample strokes and reserve space for names in map coordinates, once per scale. Panning
// translates this layout. A label leaving the screen must not reshuffle the rest of its ring.
export function plot(
  branches: Branch[],
  zoom: number,
  targetId: string | undefined,
  f: Frame,
  phone: boolean,
  measure: (name: string) => number,
) {
  const reserve = occupancy();
  const marks: Mark[] = [];
  const dots = new Set<string>();
  const background = new Set<string>();
  const size = phone ? 44 : 30;
  reserve({ left: -34, top: -34, width: 68, height: 68 });
  const target = targetId && branches.find((b) => b.item.id === targetId);
  const ordered = target ? [target, ...branches.filter((b) => b !== target)] : branches;
  const point = (b: Branch) => ({ x: b.x * f.rx * zoom, y: b.y * f.ry * zoom });
  for (const branch of ordered) {
    const p = point(branch);
    const cell = grid(p.x, p.y);
    if (dots.has(cell)) continue;
    dots.add(cell);
    const coarse = branch.item.parentId + ":" + grid(branch.x * f.rx, branch.y * f.ry);
    const start = branch.parent ? point(branch.parent) : { x: 0, y: 0 };
    const mark: Mark = {
      ...p,
      branch,
      curve: curve(start, p, branch),
      compact: false,
      background: !background.has(coarse),
    };
    background.add(coarse);
    marks.push(mark);
    const folder = branch.item.kind === "folder";
    const full = Math.max(
      size,
      Math.min(170, Math.ceil(measure(branch.item.name)) + (folder ? 48 : 34)),
    );
    const room = (f.width / 2) * zoom - Math.abs(p.x);
    const width = Math.min(full, (folder ? 2 * room : room + size / 2) - 4);
    const top = p.y - size / 2;
    if (width >= Math.min(full, 56)) {
      const left = folder
        ? p.x - width / 2
        : branch.x < 0
          ? p.x - width + size / 2
          : p.x - size / 2;
      const box = { left, top, width, height: size };
      if (reserve(box)) mark.box = box;
    }
    if (!mark.box) {
      const box = { left: p.x - size / 2, top, width: size, height: size };
      if (reserve(box)) {
        mark.box = box;
        mark.compact = true;
      }
    }
  }
  return { marks, zoom, frame: f };
}

function grid(x: number, y: number) {
  return Math.round(x / 6) + "," + Math.round(y / 6);
}

export type MapLink = { branch: Branch; box: Box; compact: boolean };

export function project(layout: ReturnType<typeof plot>, view: Point) {
  const { frame: f, zoom } = layout;
  const origin = {
    x: f.width / 2 - view.x * f.rx * zoom,
    y: f.height / 2 - view.y * f.ry * zoom,
  };
  const marks: { branch: Branch; path: string; labeled: boolean; strength: number }[] = [];
  const links: MapLink[] = [];
  for (const m of layout.marks) {
    const x = m.x + origin.x,
      y = m.y + origin.y;
    const { left: minX, right, top: minY, bottom, path } = m.curve;
    if (
      minX + origin.x > f.width ||
      right + origin.x < 0 ||
      minY + origin.y > f.height ||
      bottom + origin.y < 0
    )
      continue;
    // Keep an overview sample for each parent. Fade extra strokes as their tips travel
    // far offscreen, so a dense fan never pops out as a group at a clipping boundary.
    const distance = Math.max(Math.abs(x / f.width - 0.5), Math.abs(y / f.height - 0.5));
    const strength = m.background ? 1 : Math.min(1, 2 - distance);
    if (strength <= 0) continue;
    marks.push({ branch: m.branch, path, labeled: !!m.box, strength });
    if (!m.box) continue;
    const { width, height } = m.box;
    const top = m.box.top + origin.y;
    if (top < 0 || top + height > f.height || x < height / 2 || x + height / 2 > f.width) continue;
    const left = m.box.left + origin.x;
    const compact = m.compact || left < 0 || left + width > f.width;
    const box = compact
      ? { left: x - height / 2, top, width: height, height }
      : { left, top, width, height };
    links.push({ branch: m.branch, box, compact });
  }
  return { origin, marks, links };
}
