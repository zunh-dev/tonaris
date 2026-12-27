// Write descriptions for folders, lists, views, account defaults, and manual order (DRIFT-133).

import { iconName } from "@/features/collection/container-glyphs";

import type { Mutation } from "@tonaris/domain";

import {
  capitalized,
  kindNamed,
  quoted,
  viewNamed,
  type Described,
  type Names,
} from "./describe-kit";

export type ContainerAndViewMutation = Extract<
  Mutation,
  {
    name: `container.${string}` | `view.${string}` | `defaults.${string}` | `order.${string}`;
  }
>;

export function isContainerAndViewMutation(
  mutation: Mutation,
): mutation is ContainerAndViewMutation {
  return (
    mutation.name.startsWith("container.") ||
    mutation.name.startsWith("view.") ||
    mutation.name.startsWith("defaults.") ||
    mutation.name.startsWith("order.")
  );
}

export function describeContainerAndViewMutation(
  mutation: ContainerAndViewMutation,
  names: Names,
): Described {
  switch (mutation.name) {
    case "container.create": {
      const { kind, name } = mutation.args;
      return {
        summary: `New ${kind} '${name}'`,
        what: kindNamed(kind, name),
        subject: `'${name}'`,
      };
    }
    case "container.rename": {
      const { kind } = names.container(mutation.args.id) ?? {};
      const seen = `'${mutation.base.name}'`;
      return {
        summary: `Rename ${seen} to '${mutation.args.name}'`,
        what: `the new name for ${kindNamed(kind, mutation.base.name)}`,
        subject: seen,
      };
    }
    case "container.delete": {
      const deleted = names.container(mutation.args.id);
      const target = kindNamed(deleted?.kind, deleted?.name);
      return {
        summary: capitalized(`delete ${target}`),
        what: `the deletion of ${target}`,
        subject: capitalized(target),
      };
    }
    case "container.setColor": {
      const colored = names.container(mutation.args.id);
      const target = kindNamed(colored?.kind, colored?.name);
      return {
        summary: capitalized(
          mutation.args.color === null
            ? `clear the color of ${target}`
            : `color ${target} ${mutation.args.color}`,
        ),
        what: `the color of ${target}`,
        subject: capitalized(`the color of ${target}`),
      };
    }
    case "container.setIcon": {
      const given = names.container(mutation.args.id);
      const target = kindNamed(given?.kind, given?.name);
      return {
        summary: capitalized(
          mutation.args.icon === null
            ? `clear the icon of ${target}`
            : `give ${target} the ${iconName(mutation.args.icon).toLowerCase()} icon`,
        ),
        what: `the icon of ${target}`,
        subject: capitalized(`the icon of ${target}`),
      };
    }
    case "container.describe": {
      const described = names.container(mutation.args.id);
      const target = kindNamed(described?.kind, described?.name);
      return {
        summary: capitalized(
          mutation.args.description === null
            ? `clear the description of ${target}`
            : `describe ${target}`,
        ),
        what: `the description of ${target}`,
        subject: capitalized(`the description of ${target}`),
      };
    }
    case "container.move": {
      const moved = names.container(mutation.args.id);
      const { parentId } = mutation.args;
      const destination =
        parentId === null ? "Collection" : quoted(names.container(parentId)?.name, "a folder");
      return {
        summary: `Move ${quoted(moved?.name, `a ${moved?.kind ?? "folder or list"}`)} to ${destination}`,
        what: `the move of ${kindNamed(moved?.kind, moved?.name)}`,
        subject: capitalized(quoted(moved?.name, `a ${moved?.kind ?? "folder or list"}`)),
      };
    }
    case "view.set": {
      const view = viewNamed(mutation.args.viewKey, names);
      return {
        summary: `View options for ${view}`,
        what: `the view options for ${view}`,
        subject: `The view options for ${view}`,
      };
    }
    case "defaults.set":
      return {
        summary: "Default view options",
        what: "your default view options",
        subject: "Your default view options",
      };
    case "defaults.setLinkTarget":
      return {
        summary: "Where links open",
        what: "where your links open",
        subject: "Where your links open",
      };
    case "defaults.setHiddenServices":
      return {
        summary: "Your streaming services",
        what: "your streaming services",
        subject: "Your streaming services",
      };
    case "defaults.setServiceOrder":
      return {
        summary: "Your streaming services' order",
        what: "your streaming services' order",
        subject: "Your streaming services' order",
      };
    case "order.set": {
      const view = viewNamed(mutation.args.viewKey, names);
      return {
        summary: `Arrange ${view}`,
        what: `the order of ${view}`,
        subject: `The order of ${view}`,
      };
    }
    default:
      return mutation satisfies never;
  }
}
