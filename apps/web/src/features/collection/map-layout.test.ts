import { expect, test } from "bun:test";

import { maxContainerDepth, maxContainers, uuidv7, type Container } from "@tonaris/domain";

import { arrange, frame, mapScope, overview, plot, project, type Branch } from "./map-layout";
import { buildTree } from "./tree";

function item(
  name: string,
  parentId: string | null = null,
  kind: Container["kind"] = "folder",
): Container {
  return { id: uuidv7(), parentId, kind, name, color: null, description: null, icon: null };
}

const measure = (text: string) => text.length * 7;

test("the map follows sibling order, counts descendants and respects color overrides", () => {
  const jazz = { ...item("Jazz"), color: "teal" } as const;
  const rock = item("Rock");
  const prog = item("Prog", rock.id);
  const own = { ...item("Fusion", jazz.id, "list"), color: "violet" } as const;
  const inherited = item("Bebop", jazz.id, "list");
  const branches = arrange(
    buildTree([jazz, rock, prog, own, inherited], (siblings) => siblings.toReversed()),
    { showLists: true },
  );
  const roots = branches.filter((b) => !b.parent);
  expect(roots.map((b) => b.item.name)).toEqual(["Rock", "Jazz"]);
  expect(roots[0]!.folders).toBe(1);
  expect(roots[1]!.lists).toBe(2);
  expect(roots[1]!.children.map((b) => b.color)).toEqual(["teal", "violet"]);
  expect(roots[1]!.children[0]!.angle).toBeLessThan(roots[1]!.children[1]!.angle);
  expect(arrange(buildTree([]))).toEqual([]);
});

function checkBoxes(branches: Branch[], width: number, height: number, phone: boolean) {
  const f = frame(width, height);
  const { links } = project(plot(branches, 1, undefined, f, phone, measure), overview);
  const visible = links.map((m) => m.box);
  for (const [i, b] of visible.entries()) {
    expect(b.left).toBeGreaterThanOrEqual(0);
    expect(b.left + b.width).toBeLessThanOrEqual(width);
    expect(b.height).toBeGreaterThanOrEqual(phone ? 44 : 24);
    expect(b.top).toBeGreaterThanOrEqual(0);
    expect(b.top + b.height).toBeLessThanOrEqual(height);
    for (const a of visible.slice(0, i)) {
      expect(
        b.left + b.width <= a.left ||
          a.left + a.width <= b.left ||
          b.top + b.height <= a.top ||
          a.top + a.height <= b.top,
      ).toBe(true);
    }
  }
  return links;
}

test("all six top-level folders have room on a phone and the full fan fits on desktop", () => {
  const items = ["Electronic", "Rock", "Folk", "Classical", "Metal", "Jazz"].flatMap((name) => {
    const f = item(name);
    return [f].concat(Array.from({ length: 4 }, (_, i) => item("List " + i, f.id, "list")));
  });
  const tree = buildTree(items);
  const phone = checkBoxes(arrange(tree, { phone: true, showLists: true }), 390, 640, true);
  expect(phone.filter((m) => m.branch.depth === 1 && !m.compact)).toHaveLength(6);
  const desktop = checkBoxes(arrange(tree, { showLists: true }), 1200, 750, false);
  expect(desktop).toHaveLength(items.length);
});

test("finding a hidden tip gives it a link even at the depth and width limits", () => {
  const items: Container[] = [];
  for (let i = 1; i < maxContainerDepth; i++) items.push(item("Folder " + i, items.at(-1)?.id));
  const deepest = items.at(-1)!;
  while (items.length < maxContainers) items.push(item("List " + items.length, deepest.id, "list"));
  const branches = arrange(buildTree(items), { phone: true, showLists: true });
  expect(branches).toHaveLength(maxContainers);
  const phone = checkBoxes(branches, 360, 600, true);
  expect(phone.length).toBeLessThan(1000);
  const b = branches.find(
    (tip) => tip.item.kind === "list" && !phone.some((m) => m.branch === tip),
  )!;
  const f = frame(360, 600);
  const found = project(plot(branches, 2, b.item.id, f, true, measure), b);
  expect(found.links[0]?.branch.item.id).toBe(b.item.id);
  expect(found.links[0]?.compact).toBe(false);
});

test("a dense ring keeps the same paths and labels through a pan, including at the frame edge", () => {
  const root = item("Jazz");
  const branches = arrange(
    buildTree(
      [root].concat(Array.from({ length: 600 }, (_, i) => item("List " + i, root.id, "list"))),
    ),
    { showLists: true },
  );
  const f = frame(980, 600);
  const layout = plot(branches, 1, undefined, f, false, measure);
  const first = project(layout, overview);
  for (const distance of [1, 3, 6, 9, 15]) {
    const moved = project(layout, { x: -distance / f.rx, y: -distance / f.ry });
    expect(moved.marks.map((m) => m.path)).toEqual(first.marks.map((m) => m.path));
    expect(moved.links.map((m) => m.branch.item.id)).toEqual(
      first.links.map((m) => m.branch.item.id),
    );
    expect(moved.origin.x).toBe(first.origin.x + distance);
  }
  const clipped = project(layout, { x: 0.6, y: 0 });
  expect(clipped.marks.length).toBeGreaterThan(clipped.links.length);
  for (const { box } of clipped.links) {
    expect(box.left).toBeGreaterThanOrEqual(0);
    expect(box.left + box.width).toBeLessThanOrEqual(f.width);
  }
  const enlarged = plot(branches, 2.25, undefined, f, false, measure);
  const crossing = (dy: number) => project(enlarged, { x: 0.46, y: dy / (f.ry * 2.25) }).marks;
  const prior = crossing(24);
  const next = crossing(30);
  expect(next.map((m) => m.path)).toEqual(prior.map((m) => m.path));
  expect(next.every((m, i) => Math.abs(m.strength - prior[i]!.strength) < 0.02)).toBe(true);
  const close = project(plot(branches, 128, undefined, f, false, measure), { x: 0.46, y: 0 });
  expect(close.marks.length).toBeLessThan(300);
  expect(close.links).toHaveLength(1);
});

test("folders keep list counts and get the full arc when lists are off", () => {
  const loose = item("Unfiled", null, "list");
  const jazz = item("Jazz");
  const acoustic = item("Acoustic", jazz.id);
  const vocal = item("Vocal", jazz.id);
  const rock = item("Rock");
  const folders = [jazz, acoustic, vocal, rock];
  const tree = buildTree(
    folders.concat([
      loose,
      item("Trio", acoustic.id, "list"),
      item("Quartet", acoustic.id, "list"),
      item("New", jazz.id, "list"),
    ]),
  );
  const map = arrange(tree);
  expect(map.map((b) => b.item.name)).toEqual(["Jazz", "Rock", "Acoustic", "Vocal"]);
  const baseline = arrange(buildTree(folders));
  expect(map.map((b) => b.angle)).toEqual(baseline.map((b) => b.angle));
  expect(map.map((b) => b.color)).toEqual(baseline.map((b) => b.color));
  expect(map.map((b) => b.lists)).toEqual([3, 0, 2, 0]);
  expect(arrange(tree, { showLists: true })).toHaveLength(8);
});

test("centering a folder scopes its branches and only reveals lists at the last folder", () => {
  const jazz = item("Jazz");
  const modal = item("Modal", jazz.id);
  const albumList = item("Miles", modal.id, "list");
  const single = item("Concerts", jazz.id, "list");
  const empty = item("Empty", jazz.id);
  const other = item("Metal");
  const tree = buildTree([jazz, modal, albumList, single, empty, other]);
  const mixed = mapScope(tree, jazz.id);
  expect(mixed.automatic).toBe(false);
  const branches = arrange(tree, { roots: mixed.roots });
  expect(branches.map((b) => b.item)).toEqual([modal, empty]);
  expect(branches[0]!.lists).toBe(1);
  expect(branches.every((b) => b.parent === null && b.depth === 1)).toBe(true);
  const leaf = mapScope(tree, modal.id);
  expect(leaf.path).toEqual([jazz, modal]);
  expect(leaf.automatic).toBe(true);
  expect(
    arrange(tree, { roots: leaf.roots, showLists: leaf.automatic }).map((b) => b.item),
  ).toEqual([albumList]);
  expect(mapScope(tree, empty.id).automatic).toBe(false);
  expect(mapScope(tree, empty.id).roots).toEqual([]);
  expect(mapScope(tree, albumList.id)).toEqual(mapScope(tree));
  expect(mapScope(buildTree([other]), modal.id).center).toBeUndefined();
  expect(mapScope(buildTree([item("Only", null, "list")])).automatic).toBe(false);
  expect(tree.roots).toEqual([jazz, other]);
});
