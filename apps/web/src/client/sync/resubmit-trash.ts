// Resubmit planners for Trash purge and recovery (DRIFT-133).

import type { Collections, Plan, ResubmittableMutation, Resubmitted } from "./resubmit-kit";

export type TrashResubmitMutation = Extract<ResubmittableMutation, { name: `trash.${string}` }>;

export function remakeTrashMutation(
  { trashUnits }: Collections,
  mutation: TrashResubmitMutation,
  planned: Plan,
): Resubmitted {
  switch (mutation.name) {
    case "trash.purge": {
      const left = mutation.args.unitIds.filter((unitId) => trashUnits.has(unitId));
      if (left.length === 0) return "unchanged";
      planned.purges.push(...left);
      return planned.needs("trash.purge");
    }
    case "trash.recover": {
      if (!trashUnits.has(mutation.args.unitId)) return "unchanged";
      planned.trashRecoveries.push(mutation.args);
      return planned.needs("trash.recover");
    }
    default:
      return mutation satisfies never;
  }
}
