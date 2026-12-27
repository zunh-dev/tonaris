// Write descriptions for sharing, People, account profile, and Trash recovery/purge (DRIFT-122, DRIFT-133).

import type { Mutation } from "@tonaris/domain";

import { capitalized, quoted, type Described, type Names } from "./describe-kit";

export type SharingAccountTrashMutation = Extract<
  Mutation,
  { name: `share.${string}` | `people.${string}` | `account.${string}` | `trash.${string}` }
>;

export function describeSharingAndAccountMutation(
  mutation: SharingAccountTrashMutation,
  names: Names,
): Described {
  switch (mutation.name) {
    case "share.invite": {
      const container = quoted(
        names.container(mutation.args.containerId)?.name,
        "a folder or list",
      );
      const invitee = mutation.args.email ?? "someone";
      return {
        summary: `Invite ${invitee} to ${container}`,
        what: `the invitation to ${container}`,
        subject: capitalized(`the invitation to ${container}`),
      };
    }
    case "share.setLink": {
      const container = quoted(
        names.container(mutation.args.containerId)?.name,
        "a folder or list",
      );
      const turn = mutation.args.enabled ? "on" : "off";
      return {
        summary: `Turn ${turn} the link to ${container}`,
        what: `the link to ${container}`,
        subject: capitalized(`the link to ${container}`),
      };
    }
    case "share.resendInvitation":
      return {
        summary: "Send an invitation again",
        what: "the invitation's email",
        subject: "The invitation's email",
      };
    case "share.accept":
      return {
        summary: "Accept an invitation",
        what: "the invitation",
        subject: "The invitation",
      };
    case "share.decline":
      return {
        summary: "Decline an invitation",
        what: "the invitation",
        subject: "The invitation",
      };
    case "share.saveLink":
      return {
        summary: "Add to Shared with me",
        what: "adding to Shared with me",
        subject: "Adding to Shared with me",
      };
    case "share.copy":
      return {
        summary: `Copy '${mutation.args.name}' to your collection`,
        what: `copying '${mutation.args.name}' to your collection`,
        subject: `Copying '${mutation.args.name}'`,
      };
    case "share.removeReference":
      return {
        summary: "Remove from Shared with me",
        what: "removing from Shared with me",
        subject: "Removing from Shared with me",
      };
    case "share.leave":
      return {
        summary: "Leave a share",
        what: "leaving the share",
        subject: "Leaving the share",
      };
    case "share.revoke":
      return {
        summary: "Remove someone's access",
        what: "the removal",
        subject: "The removal",
      };
    case "share.revokePerson":
      return {
        summary: "Stop sharing with someone",
        what: "stopping sharing",
        subject: "Stopping sharing",
      };
    case "share.setRole":
      return {
        summary: "Change what someone can do",
        what: "the change of role",
        subject: "The change of role",
      };
    case "people.remove":
      return {
        summary: "Remove from People",
        what: "the removal",
        subject: "The removal",
      };
    case "account.setDisplayName":
      return {
        summary: "Change your display name",
        what: "your display name",
        subject: "Your display name",
      };
    case "account.setAvatarColor":
      return {
        summary: "Change your avatar's color",
        what: "your avatar's color",
        subject: "Your avatar's color",
      };
    case "account.setFavorites":
      return {
        summary: "Change your favorite albums",
        what: "your favorite albums",
        subject: "Your favorite albums",
      };
    case "account.setAbout":
      return {
        summary: "Change your About text",
        what: "your About text",
        subject: "Your About text",
      };
    case "trash.purge": {
      const count = mutation.args.unitIds.length;
      const items = `${count} ${count === 1 ? "item" : "items"}`;
      return {
        summary: `Delete ${items} from Trash permanently`,
        what: `the permanent deletion of ${items}`,
        subject: capitalized(items),
      };
    }
    case "trash.recover": {
      const name = names.trashUnit?.(mutation.args.unitId);
      const target = quoted(name, "an item");
      return {
        summary: `Recover ${target} from Trash`,
        what: `the recovery of ${target}`,
        subject: capitalized(target),
      };
    }
    default:
      return mutation satisfies never;
  }
}
