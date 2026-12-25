import { expect, test } from "bun:test";

import { proposalLabel, proposalTargetError, proposalOutcome, selectionValid } from "./proposals";

test("the path distinguishes identical list names and a changed destination needs a new review", () => {
  const record = { title: "Turn", artist: "Cloud" };
  const list = { kind: "list", name: "Favorites", parentId: "parent" };
  const label = (name: string) =>
    proposalLabel(
      { albumId: "a", containerId: "l" },
      record,
      list,
      new Map([["parent", { name, parentId: null }]]),
    );
  expect(label("Private")).toBe("Cloud / Turn in Private › Favorites");
  expect(proposalTargetError("membership.add", label("Private"), label("Public"))?.code).toBe(
    "validation_failed",
  );
  expect(proposalTargetError("membership.add", label("Private"), label("Private"))).toBeUndefined();
  expect(proposalOutcome({ status: "confirmed", seq: 3, result: { alreadyInList: true } })).toBe(
    "Already in this list",
  );
});

test("prerequisites must be selected and the selection is a set", () => {
  const rows = [{}, { after: [1] }, { after: [2] }];
  expect(selectionValid(rows, [2, 3])).toBe(false);
  expect(selectionValid(rows, [1, 1])).toBe(false);
  expect(selectionValid(rows, [1, 2, 3])).toBe(true);
});
