// Resubmit planners for custom fields, options, and album field values (DRIFT-133).

import { fieldValueKey, sameValue } from "@tonaris/domain";

import type { Collections, Plan, ResubmittableMutation, Resubmitted } from "./resubmit-kit";

export type FieldResubmitMutation = Extract<
  ResubmittableMutation,
  { name: `field.${string}` | `fieldValue.${string}` }
>;

export function isFieldResubmitMutation(
  mutation: ResubmittableMutation,
): mutation is FieldResubmitMutation {
  return mutation.name.startsWith("field.") || mutation.name.startsWith("fieldValue.");
}

export function remakeFieldMutation(
  { albums, fields, fieldValues }: Collections,
  mutation: FieldResubmitMutation,
  planned: Plan,
): Resubmitted {
  switch (mutation.name) {
    case "field.create": {
      if (fields.has(mutation.args.id)) return "unchanged";
      planned.fieldInserts.push(mutation.args);
      return planned.needs("field.insert");
    }
    case "field.rename": {
      const current = fields.get(mutation.args.id);
      if (!current) return "gone";
      if (current.name === mutation.args.name) return "unchanged";
      planned.fieldUpdates.set(mutation.args.id, {
        ...planned.fieldUpdates.get(mutation.args.id),
        name: mutation.args.name,
      });
      return planned.needs("field.update");
    }
    case "field.delete": {
      if (!fields.has(mutation.args.id)) return "unchanged";
      planned.fieldDeletes[mutation.args.id] = mutation.args.scopeHash;
      return planned.needs("field.delete");
    }
    case "field.changeType": {
      const fieldId = mutation.args.id;
      const current = fields.get(fieldId);
      if (!current) return "gone";
      const update = planned.fieldUpdates.get(fieldId) ?? {};
      if ((update.type ?? current.type) === mutation.args.type) return "unchanged";
      planned.fieldUpdates.set(fieldId, { ...update, type: mutation.args.type });
      return planned.needs("field.update");
    }
    case "field.addOption": {
      const { fieldId, id, label } = mutation.args;
      const current = fields.get(fieldId);
      if (!current) return "gone";
      const update = planned.fieldUpdates.get(fieldId) ?? {};
      const options = update.options ?? current.options;
      if (options.some((option) => option.id === id)) return "unchanged";
      planned.fieldUpdates.set(fieldId, { ...update, options: [...options, { id, label }] });
      return planned.needs("field.update");
    }
    case "field.renameOption": {
      const { fieldId, optionId, label } = mutation.args;
      const current = fields.get(fieldId);
      if (!current) return "gone";
      const update = planned.fieldUpdates.get(fieldId) ?? {};
      const options = update.options ?? current.options;
      const option = options.find((each) => each.id === optionId);
      if (!option) return "gone";
      if (option.label === label) return "unchanged";
      planned.fieldUpdates.set(fieldId, {
        ...update,
        options: options.map((each) => (each.id === optionId ? { id: each.id, label } : each)),
      });
      return planned.needs("field.update");
    }
    case "field.removeOption": {
      const { fieldId, optionId, scopeHash } = mutation.args;
      const current = fields.get(fieldId);
      if (!current) return "gone";
      const update = planned.fieldUpdates.get(fieldId) ?? {};
      const options = update.options ?? current.options;
      if (!options.some((option) => option.id === optionId)) return "unchanged";
      if (scopeHash !== undefined) planned.fieldConfirmed[optionId] = scopeHash;
      planned.fieldUpdates.set(fieldId, {
        ...update,
        options: options.filter((option) => option.id !== optionId),
      });
      return planned.needs("field.update");
    }
    case "fieldValue.apply": {
      const { albumId, fieldId } = mutation.args;
      if (!albums.has(albumId) || !fields.has(fieldId)) return "gone";
      const key = fieldValueKey(albumId, fieldId);
      if (fieldValues.get(key)) return "unchanged";
      planned.valueInserts.push({ albumId, fieldId, value: null });
      return planned.needs("value.insert");
    }
    case "fieldValue.set": {
      const { albumId, fieldId, value } = mutation.args;
      if (!albums.has(albumId) || !fields.has(fieldId)) return "gone";
      const key = fieldValueKey(albumId, fieldId);
      const current = fieldValues.get(key);
      if (!current) return "gone";
      if (sameValue(current.value, value)) return "unchanged";
      planned.valueUpdates.set(key, { value });
      return planned.needs("value.update");
    }
    case "fieldValue.remove": {
      const { albumId, fieldId } = mutation.args;
      if (!albums.has(albumId) || !fields.has(fieldId)) return "gone";
      const key = fieldValueKey(albumId, fieldId);
      if (!fieldValues.get(key)) return "unchanged";
      planned.valueDeletes.push(key);
      return planned.needs("value.delete");
    }
    default:
      return mutation satisfies never;
  }
}
