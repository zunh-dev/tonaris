// Shared types and phrasing helpers for describing sync writes (DS-80, DS-81, DS-107, DRIFT-133).

import type { Container, ContainerKind } from "@tonaris/domain";

/** The names the collections hold now. */
export type Names = {
  album(id: string): string | undefined;
  container(id: string): Pick<Container, "name" | "kind"> | undefined;
  /** A Trash unit's name, by ID (TON-55). */
  trashUnit?(id: string): string | undefined;
  /** A custom field's name, and an option's label, by ID (TON-50). */
  field?(id: string): string | undefined;
  option?(id: string): string | undefined;
};

export type Described = {
  /** For Activity: "Rename 'Metal' to 'Doom'". */
  summary: string;
  /** For "Couldn't save {what}": "the list 'Later'". */
  what: string;
  /** For "{subject} changed while you were editing": the record as the person last saw it. */
  subject: string;
};

export const quoted = (name: string | undefined, otherwise: string) =>
  name === undefined ? otherwise : `'${name}'`;

/** "the list 'Later'", or "a list" without a name. */
export const kindNamed = (kind: ContainerKind | undefined, name: string | undefined) =>
  name === undefined
    ? `a ${kind ?? "folder or list"}`
    : `the ${kind ?? "folder or list"} '${name}'`;

export const capitalized = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** A view by name: Collection, Unsorted, or "'Doom'". */
export function viewNamed(viewKey: string, names: Names): string {
  if (viewKey === "root") return "Collection";
  if (viewKey === "unsorted") return "Unsorted";
  return quoted(names.container(viewKey)?.name, "a folder or list");
}
