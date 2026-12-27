// Write descriptions for custom fields, options, and album field values (DRIFT-133).

import { fieldTypeNames } from "@/features/collection/field-types";

import type { Mutation } from "@tonaris/domain";

import { capitalized, quoted, type Described, type Names } from "./describe-kit";

export type FieldMutation = Extract<Mutation, { name: `field.${string}` | `fieldValue.${string}` }>;

export function isFieldMutation(mutation: Mutation): mutation is FieldMutation {
  return mutation.name.startsWith("field.") || mutation.name.startsWith("fieldValue.");
}

export function describeFieldMutation(mutation: FieldMutation, names: Names): Described {
  switch (mutation.name) {
    case "field.create": {
      const { name } = mutation.args;
      return { summary: `New field '${name}'`, what: `the field '${name}'`, subject: `'${name}'` };
    }
    case "field.rename": {
      const seen = `'${mutation.base.name}'`;
      return {
        summary: `Rename field ${seen} to '${mutation.args.name}'`,
        what: `the new name for the field ${seen}`,
        subject: `The field ${seen}`,
      };
    }
    case "field.delete": {
      const field = quoted(names.field?.(mutation.args.id), "a field");
      return {
        summary: `Delete field ${field}`,
        what: `the deletion of ${field}`,
        subject: capitalized(`field ${field}`),
      };
    }
    case "field.changeType": {
      const field = quoted(names.field?.(mutation.args.id), "a field");
      const type = fieldTypeNames[mutation.args.type];
      return {
        summary: `Change ${field} to ${type}`,
        what: `the type of ${field}`,
        subject: capitalized(`the type of ${field}`),
      };
    }
    case "field.addOption": {
      const field = quoted(names.field?.(mutation.args.fieldId), "a field");
      const option = quoted(mutation.args.label, "an option");
      return {
        summary: `Add option ${option} to ${field}`,
        what: `option ${option} of ${field}`,
        subject: capitalized(`option ${option} of ${field}`),
      };
    }
    case "field.renameOption": {
      const field = quoted(names.field?.(mutation.args.fieldId), "a field");
      const option = quoted(mutation.base.label, "an option");
      return {
        summary: `Rename option ${option} to ${quoted(mutation.args.label, "a new label")}`,
        what: `the label of ${option} in ${field}`,
        subject: capitalized(`option ${option} of ${field}`),
      };
    }
    case "field.removeOption": {
      const field = quoted(names.field?.(mutation.args.fieldId), "a field");
      const option = quoted(names.option?.(mutation.args.optionId), "an option");
      return {
        summary: `Remove option ${option} from ${field}`,
        what: `the removal of ${option} from ${field}`,
        subject: capitalized(`option ${option} of ${field}`),
      };
    }
    case "fieldValue.apply": {
      const album = quoted(names.album(mutation.args.albumId), "an album");
      const field = quoted(names.field?.(mutation.args.fieldId), "a field");
      return {
        summary: `Add ${field} to ${album}`,
        what: `${field} on ${album}`,
        subject: capitalized(`${field} of ${album}`),
      };
    }
    case "fieldValue.set": {
      const album = quoted(names.album(mutation.args.albumId), "an album");
      const field = quoted(names.field?.(mutation.args.fieldId), "a field");
      return {
        summary: `Set ${field} of ${album}`,
        what: `the value of ${field} for ${album}`,
        subject: capitalized(`${field} of ${album}`),
      };
    }
    case "fieldValue.remove": {
      const album = quoted(names.album(mutation.args.albumId), "an album");
      const field = quoted(names.field?.(mutation.args.fieldId), "a field");
      return {
        summary: `Remove ${field} from ${album}`,
        what: `the removal of ${field} from ${album}`,
        subject: capitalized(`${field} of ${album}`),
      };
    }
    default:
      return mutation satisfies never;
  }
}
