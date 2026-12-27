// Resubmit planners for folders, lists, views, account defaults, and manual order (DRIFT-133).

import {
  positionKey,
  sameServices,
  servicesInOrder,
  unsetView,
  viewDefaultsFields,
  viewPrefsFields,
  type Container,
} from "@tonaris/domain";

import {
  viewGone,
  type Collections,
  type Plan,
  type ResubmittableMutation,
  type Resubmitted,
} from "./resubmit-kit";
import { defaultsKey } from "./views";
import { diffFields } from "./writes";

export type ContainerAndViewResubmitMutation = Extract<
  ResubmittableMutation,
  {
    name: `container.${string}` | `view.${string}` | `defaults.${string}` | `order.${string}`;
  }
>;

export function isContainerAndViewResubmitMutation(
  mutation: ResubmittableMutation,
): mutation is ContainerAndViewResubmitMutation {
  return (
    mutation.name.startsWith("container.") ||
    mutation.name.startsWith("view.") ||
    mutation.name.startsWith("defaults.") ||
    mutation.name.startsWith("order.")
  );
}

function updateContainerField<K extends keyof Container>(
  { containers }: Collections,
  id: string,
  field: K,
  next: Container[K],
  planned: Plan,
): Resubmitted {
  const current = containers.get(id);
  if (!current) return "gone";
  if (current[field] === next) return "unchanged";
  planned.containerUpdates.set(id, { ...planned.containerUpdates.get(id), [field]: next });
  return planned.needs("container.update");
}

export function remakeContainerAndViewMutation(
  client: Collections,
  mutation: ContainerAndViewResubmitMutation,
  planned: Plan,
): Resubmitted {
  const { containers, views, defaults, positions } = client;
  switch (mutation.name) {
    case "container.create": {
      if (containers.has(mutation.args.id)) return "unchanged";
      planned.containerInserts.push({
        ...mutation.args,
        description: null,
        color: null,
        icon: null,
      });
      return planned.needs("container.insert");
    }
    case "container.rename":
      return updateContainerField(client, mutation.args.id, "name", mutation.args.name, planned);
    case "container.move":
      return updateContainerField(
        client,
        mutation.args.id,
        "parentId",
        mutation.args.parentId,
        planned,
      );
    case "container.describe":
      return updateContainerField(
        client,
        mutation.args.id,
        "description",
        mutation.args.description,
        planned,
      );
    case "container.setColor":
      return updateContainerField(client, mutation.args.id, "color", mutation.args.color, planned);
    case "container.setIcon":
      return updateContainerField(client, mutation.args.id, "icon", mutation.args.icon, planned);
    case "container.delete": {
      if (!containers.has(mutation.args.id)) return "unchanged";
      planned.trashDeletes.push(mutation.args.id);
      return planned.needs("trash.delete");
    }
    case "view.set": {
      const { viewKey, ...attempted } = mutation.args;
      if (viewGone(containers, viewKey)) return "gone";
      const saved = views.get(viewKey);
      const current = { ...unsetView(viewKey), ...saved };
      const changes = diffFields(viewPrefsFields, current, attempted)?.args;
      if (!changes) return "unchanged";
      const target = { ...current, ...changes };
      if (viewPrefsFields.every((field) => target[field] === null)) {
        planned.viewDeletes.push(viewKey);
        return planned.needs("view.delete");
      }
      if (!saved) {
        planned.viewInserts.push(target);
        return planned.needs("view.insert");
      }
      planned.viewUpdates.set(viewKey, { ...planned.viewUpdates.get(viewKey), ...changes });
      return planned.needs("view.update");
    }
    case "defaults.set": {
      const current = defaults.get(defaultsKey);
      if (!current) return "gone";
      const changes = diffFields(
        viewDefaultsFields,
        { gatefold: false, ...current },
        mutation.args,
      )?.args;
      if (!changes) return "unchanged";
      Object.assign(planned.defaultsUpdate, changes);
      return planned.needs("defaults.update");
    }
    case "defaults.setLinkTarget": {
      const current = defaults.get(defaultsKey);
      if (!current) return "gone";
      if (current.linkTarget === mutation.args.linkTarget) return "unchanged";
      planned.defaultsUpdate.linkTarget = mutation.args.linkTarget;
      return planned.needs("defaults.update");
    }
    case "defaults.setHiddenServices": {
      const current = defaults.get(defaultsKey);
      if (!current) return "gone";
      if (sameServices(current.hiddenServices, mutation.args.hiddenServices)) return "unchanged";
      planned.defaultsUpdate.hiddenServices = mutation.args.hiddenServices;
      return planned.needs("defaults.update");
    }
    case "defaults.setServiceOrder": {
      const current = defaults.get(defaultsKey);
      if (!current) return "gone";
      const order = servicesInOrder(mutation.args.serviceOrder);
      if (servicesInOrder(current.serviceOrder).join(",") === order.join(",")) return "unchanged";
      planned.defaultsUpdate.serviceOrder = order;
      return planned.needs("defaults.update");
    }
    case "order.set": {
      const { viewKey, keys } = mutation.args;
      if (viewGone(containers, viewKey)) return "gone";
      const changed = new Map(
        Object.entries(keys).filter(
          ([itemId, key]) => (positions.get(positionKey(viewKey, itemId))?.key ?? null) !== key,
        ),
      );
      if (changed.size === 0) return "unchanged";
      planned.orders.push({ viewKey, keys: changed });
      return planned.needs("order");
    }
    default:
      return mutation satisfies never;
  }
}
