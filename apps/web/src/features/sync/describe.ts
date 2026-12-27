// How the save-state interface names a write (DS-80, DS-81, DS-107, DRIFT-122, DRIFT-133): dispatches across
// per-aggregate describers with compile-time exhaustiveness and formats compare-and-set fields with the domain's
// exhaustive `mutationFieldLabels`.

import { iconName } from "@/features/collection/container-glyphs";
import { fieldTypeNames } from "@/features/collection/field-types";

import {
  containerIcons,
  fieldTypes,
  groupNames,
  isUuid,
  mutationFieldLabels,
  serviceNames,
  servicesInOrder,
  streamingServices,
  viewDefaultsFields,
  viewPrefsFields,
  type FieldConflict,
  type Mutation,
  type Outcome,
  type OutcomeStatus,
  type StreamingService,
} from "@tonaris/domain";

import { describeAlbumMutation, isAlbumMutation } from "./describe-albums";
import {
  describeContainerAndViewMutation,
  isContainerAndViewMutation,
} from "./describe-containers";
import { describeFieldMutation, isFieldMutation } from "./describe-fields";
import type { Described, Names } from "./describe-kit";
import { describeSharingAndAccountMutation } from "./describe-sharing";
import { problemSentence } from "./problems";

export type { Described, Names };

/** Whether a conflicting field is an item's place in an arrangement: its field is the item's ID (TS-16). */
const isPlace = (field: string) => isUuid(field);

export function describeWrite(mutation: Mutation, names: Names): Described {
  if (isAlbumMutation(mutation)) return describeAlbumMutation(mutation, names);
  if (isContainerAndViewMutation(mutation)) {
    return describeContainerAndViewMutation(mutation, names);
  }
  if (isFieldMutation(mutation)) return describeFieldMutation(mutation, names);
  return describeSharingAndAccountMutation(mutation, names);
}

const generalReason = "Tonaris couldn't save this change. Try again.";

/**
 * Why a failed write wasn't saved (FR-13.1, DS-107): the server's explanation, written for people, or else what
 * its code means.
 */
export function reasonOf(outcome: Outcome | undefined): string {
  if (outcome?.status !== "failed") return generalReason;
  return problemSentence(outcome.problem, problemSentence(outcome.code, generalReason));
}

/** Why a write made again can't be saved: its record is gone (DS-80, DS-84). */
export const goneReason = "It no longer exists, so it can't be saved again.";

/** A count of changes: "1 change", "3 changes". */
export const changes = (n: number) => (n === 1 ? "1 change" : `${n} changes`);

/** A save state in words, beside its marker (DS-80, DS-84, DS-115). */
export const statusLabels: Record<OutcomeStatus, string> = {
  pending: "Saving…",
  unconfirmed: "Waiting to confirm",
  failed: "Couldn't save",
  conflict: "Changed elsewhere",
  skipped: "Skipped",
  needs_input: "Needs your choice",
  needs_approval: "Waiting for your approval",
  confirmed: "Saved",
};

/** Exhaustive field labels from the domain, checked against every mutation's `base` keys (DRIFT-122). */
const fieldLabels = new Map<string, string>(Object.entries(mutationFieldLabels));

/** A conflicting field's name in the review (DS-80): an item's place is named by the item. */
export function fieldLabel(field: string, names?: Names): string {
  if (isPlace(field)) {
    const name = names?.album(field) ?? names?.container(field)?.name;
    return name === undefined ? "Place of an item" : `Place of '${name}'`;
  }
  return fieldLabels.get(field) ?? field;
}

/** Release types in words, as their groups are named (DS-43). */
const releaseTypeNames: Partial<Record<string, string>> = groupNames;

/** A Grid/Rows choice and the Gatefold flag describe a single layout (FR-09.4).
 * A field absent from the conflicts still matches the base, even if the user changed it. */
export function conflictRows(mutation: Mutation, conflicts: readonly FieldConflict[]) {
  if (mutation.name !== "view.set" && mutation.name !== "defaults.set") return conflicts;
  const { args, base } = mutation;
  if (args.gatefold === undefined || args.layout === undefined) return conflicts;
  const layout = conflicts.find((c) => c.field === "layout");
  const gate = conflicts.find((c) => c.field === "gatefold");
  if (!layout && !gate) return conflicts;
  const currentGate = gate ? gate.current : base.gatefold;
  // Both are Gatefold but the underlying Grid/Rows choice changed.
  if (currentGate === true && args.gatefold) return conflicts;
  return [
    ...conflicts.filter((c) => c.field !== "layout" && c.field !== "gatefold"),
    {
      field: "layout",
      current: currentGate === true ? "Gatefold" : layout ? layout.current : base.layout,
      attempted: args.gatefold ? "Gatefold" : args.layout,
    },
  ];
}

/** The words for view options' values (DS-49). */
const presentationValues: Record<string, string> = {
  year: "Year",
  name: "Name",
  created: "Created",
  manual: "Manual",
  asc: "Ascending",
  desc: "Descending",
  rows: "Rows",
  grid: "Grid",
};

/** A view's choices and the account defaults for views (FR-11.7). */
const presentationFields = new Set<string>([...viewPrefsFields, ...viewDefaultsFields]);
const iconLabels = new Map<string, string>(containerIcons.map((icon) => [icon, iconName(icon)]));
const fieldTypeLabels = new Map<string, string>(
  fieldTypes.map((type) => [type, fieldTypeNames[type]]),
);

/**
 * A conflicting field's value in the review: "—" when empty, folders by name, the root as "Collection", a view
 * choice in words, "Account default" when not made, and an item's place as where it is or where the person put it
 * (`side`), since its key means nothing to people.
 */
export function fieldValue(
  field: string,
  value: unknown,
  names: Names,
  side: "current" | "attempted" = "current",
): string {
  if (isPlace(field)) {
    if (value === null || value === undefined) return "Not arranged";
    return side === "current" ? "Placed elsewhere" : "Your place";
  }
  if (field === "headerAlbumId") {
    if (value === null || value === undefined) return "Auto";
    return (typeof value === "string" && names.album(value)) || "An album no longer here";
  }
  if (field === "headerPosition") {
    if (value === null || value === undefined) return "Auto";
    return typeof value === "number" ? `${value}%` : "—";
  }
  if (field === "headerQuiet") {
    return value === true ? "On" : "Off";
  }
  if (presentationFields.has(field)) {
    if (value === null || value === undefined) return "Account default";
    if (field === "grouped") return value === true ? "Release type" : "None";
    if (field === "gatefold") return value === true ? "On" : "Off";
    return typeof value === "string" ? (presentationValues[value] ?? value) : "—";
  }
  if (field === "linkTarget") return value === "app" ? "App" : "Web page";
  // The services turned off, named; none off means all on (TON-138).
  if (field === "hiddenServices" && Array.isArray(value)) {
    const off = streamingServices
      .filter((service) => value.includes(service))
      .map((service) => serviceNames[service]);
    return off.length === 0 ? "All on" : `Off: ${off.join(", ")}`;
  }
  // The services in the person's order, each named (TON-282).
  if (field === "serviceOrder" && Array.isArray(value)) {
    const order = value.filter((service): service is StreamingService =>
      streamingServices.some((each) => each === service),
    );
    return servicesInOrder(order)
      .map((service) => serviceNames[service])
      .join(", ");
  }
  if (field === "parentId") {
    if (value === null) return "Collection";
    return (typeof value === "string" && names.container(value)?.name) || "A folder no longer here";
  }
  if (value === null || value === undefined || value === "") return "—";
  if (typeof value === "boolean") return value ? "Yes" : "No";
  if (field === "icon" && typeof value === "string") {
    return iconLabels.get(value) ?? value;
  }
  if (field === "type" && typeof value === "string") {
    return fieldTypeLabels.get(value) ?? value;
  }
  // A custom field's choice: its options' labels (TON-50).
  if (field === "value" && Array.isArray(value)) {
    return value
      .map((id) => (typeof id === "string" && names.option?.(id)) || "An option")
      .join(", ");
  }
  if (field === "value" && typeof value === "string" && names.option?.(value)) {
    return names.option(value) ?? value;
  }
  if (field === "releaseType" && typeof value === "string") {
    return releaseTypeNames[value] ?? value;
  }
  return typeof value === "string" || typeof value === "number" ? String(value) : "—";
}
