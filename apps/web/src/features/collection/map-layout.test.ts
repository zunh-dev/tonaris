import { expect, test } from "bun:test";

import { maxContainerDepth, maxContainers, uuidv7, type Container } from "@tonaris/domain";

import { arrange, frame, overview, project, type Branch } from "./map-layout";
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
  const { marks } = project(branches, overview, frame(width, height), phone, measure);
  const visible = marks.flatMap((m) => (m.box ? [m.box] : []));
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
  return marks;
}

test("all six top-level folders have room on a phone and the full fan fits on desktop", () => {
  const items = ["Electronic", "Rock", "Folk", "Classical", "Metal", "Jazz"].flatMap((name) => {
    const f = item(name);
    return [f].concat(Array.from({ length: 4 }, (_, i) => item("List " + i, f.id, "list")));
  });
  const tree = buildTree(items);
  const phone = checkBoxes(arrange(tree, true), 390, 640, true);
  expect(phone.filter((m) => m.branch.depth === 1 && m.box && !m.compact)).toHaveLength(6);
  const desktop = checkBoxes(arrange(tree), 1200, 750, false);
  expect(desktop.filter((m) => m.box)).toHaveLength(items.length);
});

test("finding a hidden tip gives it a link even at the depth and width limits", () => {
  const items: Container[] = [];
  for (let i = 1; i < maxContainerDepth; i++) items.push(item("Folder " + i, items.at(-1)?.id));
  const deepest = items.at(-1)!;
  while (items.length < maxContainers) items.push(item("List " + items.length, deepest.id, "list"));
  const branches = arrange(buildTree(items), true);
  expect(branches).toHaveLength(maxContainers);
  const phone = checkBoxes(branches, 360, 600, true);
  expect(phone.length).toBeLessThan(1000);
  const b = branches.find(
    (tip) => tip.item.kind === "list" && !phone.some((m) => m.box && m.branch === tip),
  )!;
  const found = project(
    branches,
    { x: b.x, y: b.y, zoom: 2, target: b.item.id },
    frame(360, 600),
    true,
    measure,
  );
  expect(found.marks[0]?.box).toBeDefined();
  expect(found.marks[0]?.branch.item.id).toBe(b.item.id);
  expect(found.marks[0]?.compact).toBe(false);
});
