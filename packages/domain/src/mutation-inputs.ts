// Mutation inputs for the domain registry and its adapters (TS-20, TS-21).
import { albumImportArgsSchema } from "./album-import";
import { albumCreateMutationArgsSchema, albumFieldsSchema, artworkUrlSchema } from "./albums";
import { captureArgsSchema } from "./capture";
import { containerColors, containerFieldsSchema, containerIcons } from "./containers";
import { fieldDeleteArgsSchema } from "./field-deletion";
import {
  fieldAddOptionArgsSchema,
  fieldChangeTypeArgsSchema,
  fieldRemoveOptionArgsSchema,
  fieldRenameOptionArgsSchema,
} from "./field-options";
import { fieldValueDataSchema } from "./field-values";
import { fieldCreateArgsSchema, fieldTypes } from "./fields";
import { streamingServices } from "./links";
import { personArgsSchema } from "./people";
import { setAboutArgsSchema, setAvatarColorArgsSchema, setFavoritesArgsSchema } from "./profiles";
import { linkRemoveArgsSchema, linkSetArgsSchema } from "./service-links";
import { shareCopyArgsSchema } from "./share-copy";
import {
  grantArgsSchema,
  shareSetRoleArgsSchema,
  leaveArgsSchema,
  removeReferenceArgsSchema,
  saveLinkArgsSchema,
  setDisplayNameArgsSchema,
  shareInviteArgsSchema,
  shareSetLinkArgsSchema,
} from "./sharing";
import {
  albumDeleteArgsSchema,
  containerDeleteArgsSchema,
  trashPurgeArgsSchema,
  trashRecoverArgsSchema,
} from "./trash";
import { linkTargets, viewDefaultsSchema, viewKeySchema, viewPrefsFieldsSchema } from "./views";
import { z } from "./zod";

const mutationId = z.uuid({ version: "v7" }).meta({
  description: "Made once per intent by the client, and sent again on every retry (TS-22).",
});

/** `album.create`: the client chooses the ID (TS-10), so a retried create can't make a second album. */
export const albumCreateSchema = z.object({
  mutationId,
  name: z.literal("album.create"),
  args: albumCreateMutationArgsSchema,
});

/**
 * `album.update`: `base` holds the prior value of every field in `args` (TS-21). A field whose saved value
 * differs from its base is a conflict, and nothing is applied.
 */
export const albumUpdateSchema = z.object({
  mutationId,
  name: z.literal("album.update"),
  args: albumFieldsSchema.partial().extend({ id: z.uuid() }),
  base: albumFieldsSchema.partial(),
});

/**
 * `album.setArtwork`: sets or clears an album's artwork URL (FR-03.4), if it is still `base.artworkUrl` (TS-21). An
 * album's artwork has its own mutation, so `album.create` and `album.update` keep their shapes (TS-09).
 */
export const albumSetArtworkSchema = z.object({
  mutationId,
  name: z.literal("album.setArtwork"),
  args: z.object({ id: z.uuid(), artworkUrl: artworkUrlSchema }),
  base: z.object({ artworkUrl: z.string().nullable() }),
});

/**
 * `album.capture`: saves the album a pasted link names, reusing the owner's album when it is the same one, in Trash or
 * not (FR-02.9, FR-14.4). The server asks metadata sources first, so it may answer `409 in_progress` to a copy sent
 * while it runs (TS-22). It answers `needs_input` for a choice or missing details; resubmit with them (TS-26).
 */
export const albumCaptureSchema = z.object({
  mutationId,
  name: z.literal("album.capture"),
  args: captureArgsSchema,
});

/**
 * `album.import`: saves one album from the person's own values and its link, asking no metadata source (FR-02.13). The
 * owner's album with the same link, in Trash or not, is reused, and gets only the values it is missing. Its result is
 * a `CaptureResult`.
 */
export const albumImportSchema = z.object({
  mutationId,
  name: z.literal("album.import"),
  args: albumImportArgsSchema,
});

/** `field.create`: defines a custom field, with a choice field's options (FR-03.6), with the client's IDs (TS-10). */
export const fieldCreateSchema = z.object({
  mutationId,
  name: z.literal("field.create"),
  args: fieldCreateArgsSchema,
});

/** `field.rename`: renames a field everywhere (FR-03.11); `base.name` is the name the client last saw (TS-21). */
export const fieldRenameSchema = z.object({
  mutationId,
  name: z.literal("field.rename"),
  args: z.object({ id: z.uuid(), name: z.string() }),
  base: z.object({ name: z.string() }),
});

/**
 * `field.changeType`: changes a field's type while no album uses it, in Trash or not, even empty (FR-03.12).
 * Options stay between single and multiple choice, and are discarded for any other type; the `confirmed` outcome's
 * `result` names those discarded (FR-03.13). A used field is `field_in_use`.
 */
export const fieldChangeTypeSchema = z.object({
  mutationId,
  name: z.literal("field.changeType"),
  args: fieldChangeTypeArgsSchema,
  base: z.object({ type: z.enum(fieldTypes) }),
});

/** `field.addOption`: adds an option at the end of a choice field, with the client's ID (FR-03.15, TS-10). */
export const fieldAddOptionSchema = z.object({
  mutationId,
  name: z.literal("field.addOption"),
  args: fieldAddOptionArgsSchema,
});

/** `field.renameOption`: relabels an option, keeping its selections (FR-03.16); `base.label` as last seen (TS-21). */
export const fieldRenameOptionSchema = z.object({
  mutationId,
  name: z.literal("field.renameOption"),
  args: fieldRenameOptionArgsSchema,
  base: z.object({ label: z.string() }),
});

/**
 * `field.removeOption`: removes an option, clearing it from every album, Trash included (FR-03.17). A chosen option
 * needs `scopeHash` from its removal read (TS-14); without it, or with a stale one, it is `field_in_use`.
 */
export const fieldRemoveOptionSchema = z.object({
  mutationId,
  name: z.literal("field.removeOption"),
  args: fieldRemoveOptionArgsSchema,
});

/**
 * `field.delete`: deletes a field permanently, with its options and every album's usage and value, Trash included
 * (FR-03.18). Always confirmed: `scopeHash` comes from its deletion read (TS-14); a stale one is `field_in_use`.
 */
export const fieldDeleteSchema = z.object({
  mutationId,
  name: z.literal("field.delete"),
  args: fieldDeleteArgsSchema,
});

/**
 * `container.delete`: moves a folder or list, with its active descendants, to Trash as one unit, whose ID the client
 * chose (FR-01.11, FR-01.13, TS-10). Albums left in no active list enter Unsorted.
 */
export const containerDeleteSchema = z.object({
  mutationId,
  name: z.literal("container.delete"),
  args: containerDeleteArgsSchema,
});

/**
 * `trash.recover`: returns a unit from Trash to its root's parent, or to `parentId`, named as before or `name`
 * (FR-01.14 to FR-01.16). It answers `needs_input` for a destination when the parent isn't active, and for a name when
 * it is taken there; resubmit with the choice (TS-26).
 */
/**
 * `album.delete`: moves an album to Trash as its own unit, whose ID the client chose (FR-14.1, TS-10). It leaves every
 * list and Unsorted; its information, links, field values and entries are kept for its restore.
 */
export const albumDeleteSchema = z.object({
  mutationId,
  name: z.literal("album.delete"),
  args: albumDeleteArgsSchema,
});

/**
 * `trash.purge`: removes units from Trash for good, early (FR-01.18): those the owner confirmed, or all for Empty Trash.
 * App-only (X-03). Its `confirmed` result is `{purged, gone}`, the units removed and those no longer in Trash.
 */
export const trashPurgeSchema = z.object({
  mutationId,
  name: z.literal("trash.purge"),
  args: trashPurgeArgsSchema,
});

export const trashRecoverSchema = z.object({
  mutationId,
  name: z.literal("trash.recover"),
  args: trashRecoverArgsSchema,
});

const fieldValueArgs = z.object({ albumId: z.uuid(), fieldId: z.uuid() });

/** `fieldValue.apply`: applies a custom field to an album, empty (FR-03.7). Already applied, it changes nothing. */
export const fieldValueApplySchema = z.object({
  mutationId,
  name: z.literal("fieldValue.apply"),
  args: fieldValueArgs,
});

/**
 * `fieldValue.set`: sets or clears the value of a field the album applies (FR-03.7, FR-03.10). `base.value` is the
 * value the client last saw (TS-21). Null empties it; the field stays applied.
 */
export const fieldValueSetSchema = z.object({
  mutationId,
  name: z.literal("fieldValue.set"),
  args: fieldValueArgs.extend({ value: fieldValueDataSchema }),
  base: z.object({ value: fieldValueDataSchema }),
});

/** `fieldValue.remove`: takes a field off an album with its value (FR-03.8). Already unused, it changes nothing. */
export const fieldValueRemoveSchema = z.object({
  mutationId,
  name: z.literal("fieldValue.remove"),
  args: fieldValueArgs,
});

/**
 * `container.create`: a folder or list at the root (`parentId` null) or in a folder, with the client's ID
 * (TS-10), so a retried create can't make a second one (FR-01.1).
 */
export const containerCreateSchema = z.object({
  mutationId,
  name: z.literal("container.create"),
  args: containerFieldsSchema.extend({ id: z.uuid({ version: "v7" }) }),
});

/**
 * `container.describe`: sets a folder's or list's description, in simple Markdown (TON-292), or clears it with null or empty text
 * (FR-03.5); `base.description` is the one the client last saw (TS-21). At most 2,000 characters.
 */
export const containerDescribeSchema = z.object({
  mutationId,
  name: z.literal("container.describe"),
  args: z.object({ id: z.uuid(), description: z.string().nullable() }),
  base: z.object({ description: z.string().nullable() }),
});

/** One description per album, with the same input rules and base as a list (FR-03.5). */
export const albumDescribeSchema = containerDescribeSchema.extend({
  name: z.literal("album.describe"),
});

/**
 * `container.setColor`: sets a folder's or list's own color, or clears it with null (TON-175); `base.color` is the one
 * the client last saw (TS-21).
 */
export const containerSetColorSchema = z.object({
  mutationId,
  name: z.literal("container.setColor"),
  args: z.object({ id: z.uuid(), color: z.enum(containerColors).nullable() }),
  base: z.object({ color: z.enum(containerColors).nullable() }),
});

/**
 * `container.setIcon`: sets a folder's or list's icon, or clears it with null (TON-306); `base.icon` is the one the
 * client last saw (TS-21).
 */
export const containerSetIconSchema = z.object({
  mutationId,
  name: z.literal("container.setIcon"),
  args: z.object({ id: z.uuid(), icon: z.enum(containerIcons).nullable() }),
  base: z.object({ icon: z.enum(containerIcons).nullable() }),
});

/** `container.rename`: `base.name` is the name the client last saw (TS-21, FR-01.3). */
export const containerRenameSchema = z.object({
  mutationId,
  name: z.literal("container.rename"),
  args: z.object({ id: z.uuid(), name: z.string() }),
  base: z.object({ name: z.string() }),
});

/**
 * `container.move`: to another folder, or to the root with `parentId` null. `base.parentId` is the parent the
 * client last saw (TS-21). The container keeps its ID, so everything under it moves along (FR-01.4, FR-01.5).
 */
export const containerMoveSchema = z.object({
  mutationId,
  name: z.literal("container.move"),
  args: z.object({ id: z.uuid(), parentId: z.uuid().nullable() }),
  base: z.object({ parentId: z.uuid().nullable() }),
});

const entryArgs = z.object({ listId: z.uuid(), albumId: z.uuid() });

/**
 * `membership.add`: puts an album in a list (FR-01.6). An album already there keeps its entry, and the outcome's
 * `result` says so (`MembershipAddResult`, FR-01.7). There is no `base`: an entry has nothing to edit.
 */
export const membershipAddSchema = z.object({
  mutationId,
  name: z.literal("membership.add"),
  args: entryArgs.extend({
    undoRemovalId: z
      .uuid()
      .optional()
      .meta({ description: "Undo the editor’s own recent membership.remove by its mutation ID." }),
  }),
});

/**
 * `membership.remove`: takes an album out of a list. The album stays in the collection, in Unsorted when it is
 * in no list (FR-01.8). Removing an entry that isn't there changes nothing.
 */
export const membershipRemoveSchema = z.object({
  mutationId,
  name: z.literal("membership.remove"),
  args: entryArgs,
});

/**
 * `link.set`: adds an album's link for a service, or replaces it (FR-06.3). `url` is the link as pasted; the server
 * reads it (TS-40) and stores its canonical URL. `base.url` is the link the client last saw, null for none (TS-21).
 */
export const linkSetSchema = z.object({
  mutationId,
  name: z.literal("link.set"),
  args: linkSetArgsSchema,
  base: z.object({ url: z.string().nullable() }),
});

/** `link.remove`: removes an album's link for a service, if it is still `base.url` (FR-06.3, TS-21). */
export const linkRemoveSchema = z.object({
  mutationId,
  name: z.literal("link.remove"),
  args: linkRemoveArgsSchema,
  base: z.object({ url: z.string() }),
});

/**
 * `view.set`: remembers or clears a person's choices for one view (FR-11.7). A field left out stays; null clears it
 * back to the account default. The sort's mode and direction change together. `base` holds the prior value of every
 * field in `args`, null for one not set (TS-21, FR-09.4). Clearing every field forgets the view.
 */
export const viewSetSchema = z.object({
  mutationId,
  name: z.literal("view.set"),
  args: viewPrefsFieldsSchema.partial().extend({ viewKey: viewKeySchema }),
  base: viewPrefsFieldsSchema.partial(),
});

/** `defaults.set`: changes some of a person's account defaults; `base` holds their prior values (TS-21). */
export const defaultsSetSchema = z.object({
  mutationId,
  name: z.literal("defaults.set"),
  args: viewDefaultsSchema.partial(),
  base: viewDefaultsSchema.partial(),
});

/**
 * `defaults.setLinkTarget`: sets where the person's service links open, `web` or `app` (FR-06.6, TON-104); `base`
 * holds the prior setting (TS-21).
 */
export const defaultsSetLinkTargetSchema = z.object({
  mutationId,
  name: z.literal("defaults.setLinkTarget"),
  args: z.object({ linkTarget: z.enum(linkTargets) }),
  base: z.object({ linkTarget: z.enum(linkTargets) }),
});

/**
 * `defaults.setHiddenServices`: sets the streaming services the person turned off, whose empty link fields stay out
 * of sight (TON-138); `base` holds the prior list (TS-21).
 */
export const defaultsSetHiddenServicesSchema = z.object({
  mutationId,
  name: z.literal("defaults.setHiddenServices"),
  args: z.object({ hiddenServices: z.array(z.enum(streamingServices)) }),
  base: z.object({ hiddenServices: z.array(z.enum(streamingServices)) }),
});

/**
 * `defaults.setServiceOrder`: sets the order the person wants their streaming services in, the one they use most first
 * (TON-282); `base` holds the prior order (TS-21).
 */
export const defaultsSetServiceOrderSchema = z.object({
  mutationId,
  name: z.literal("defaults.setServiceOrder"),
  args: z.object({ serviceOrder: z.array(z.enum(streamingServices)) }),
  base: z.object({ serviceOrder: z.array(z.enum(streamingServices)) }),
});

/**
 * `order.set`: places items in one of the person's views, as one move (TS-16, FR-05.2). `keys` maps each item's ID to
 * its new fractional-index key, or null to clear its place; `base` maps each to its key before, null for none
 * (TS-21). Every item must be in the view.
 */
export const orderSetSchema = z.object({
  mutationId,
  name: z.literal("order.set"),
  args: z.object({
    viewKey: viewKeySchema,
    keys: z.record(z.uuid(), z.string().nullable()),
  }),
  base: z.record(z.uuid(), z.string().nullable()),
});

/** `membership.add`'s `result` in a `confirmed` outcome. */
export const membershipAddResultSchema = z
  .object({
    alreadyInList: z.boolean().meta({
      description: "The album was already in the list: its entry was kept unchanged (FR-01.7).",
    }),
  })
  .meta({ description: "What `membership.add` reports (FR-01.7)." });
export type MembershipAddResult = z.infer<typeof membershipAddResultSchema>;

/** One write, from the app or MCP (TS-20). */
/**
 * `share.invite`: invites an existing account to view or edit a folder or list, by address or as one of the owner's
 * people (FR-07.4, FR-07.23). App-only (X-03).
 */
export const shareInviteSchema = z.object({
  mutationId,
  name: z.literal("share.invite"),
  args: shareInviteArgsSchema,
});

/** `share.setLink`: turns a folder's or list's link on or off (FR-07.1, FR-07.16). App-only (X-03). */
export const shareSetLinkSchema = z.object({
  mutationId,
  name: z.literal("share.setLink"),
  args: shareSetLinkArgsSchema,
});

/** `share.resendInvitation`: emails a pending invitation again (FR-07.5). App-only (X-03). */
export const shareResendInvitationSchema = z.object({
  mutationId,
  name: z.literal("share.resendInvitation"),
  args: grantArgsSchema,
});

/** `share.accept`: the recipient accepts an invitation (FR-07.6). App-only (X-03). */
export const shareAcceptSchema = z.object({
  mutationId,
  name: z.literal("share.accept"),
  args: grantArgsSchema,
});

/** `share.decline`: the recipient declines an invitation (FR-07.6). App-only (X-03). */
export const shareDeclineSchema = z.object({
  mutationId,
  name: z.literal("share.decline"),
  args: grantArgsSchema,
});

/** `share.leave`: the viewer leaves a share they accepted by invitation (FR-07.7). App-only (X-03). */
export const shareLeaveSchema = z.object({
  mutationId,
  name: z.literal("share.leave"),
  args: leaveArgsSchema,
});

/** `share.setRole`: the owner changes an invitation's role (FR-07.15, FR-07.18). App-only (X-03). */
export const shareSetRoleSchema = z.object({
  mutationId,
  name: z.literal("share.setRole"),
  args: shareSetRoleArgsSchema,
});

/** `share.revoke`: the owner revokes an invitation (FR-07.15). App-only (X-03). */
export const shareRevokeSchema = z.object({
  mutationId,
  name: z.literal("share.revoke"),
  args: grantArgsSchema,
});

/**
 * `share.saveLink`: keeps a link's folder or list in Shared with me (FR-07.13). A Manage collection agent may save one
 * too (FR-10.4).
 */
export const shareSaveLinkSchema = z.object({
  mutationId,
  name: z.literal("share.saveLink"),
  args: saveLinkArgsSchema,
});

/**
 * `share.removeReference`: drops a folder or list from Shared with me (FR-07.13). A Manage collection agent may remove
 * one too (FR-10.4).
 */
export const shareRemoveReferenceSchema = z.object({
  mutationId,
  name: z.literal("share.removeReference"),
  args: removeReferenceArgsSchema,
});

/**
 * `share.copy`: copies a shared folder or list, with what is inside, into the person's collection (FR-07.22). All or
 * nothing within their limits; its `result` names the copy and its albums, added and reused. An MCP client copies only
 * after the person approves it (FR-10.6).
 */
export const shareCopySchema = z.object({
  mutationId,
  name: z.literal("share.copy"),
  args: shareCopyArgsSchema,
});

/** `share.revokePerson`: the owner revokes every invitation of theirs to one person (FR-07.15, FR-07.24). App-only. */
export const shareRevokePersonSchema = z.object({
  mutationId,
  name: z.literal("share.revokePerson"),
  args: personArgsSchema,
});

/** `people.remove`: hides someone from the person's People until a later invitation (FR-07.24). App-only (X-03). */
export const peopleRemoveSchema = z.object({
  mutationId,
  name: z.literal("people.remove"),
  args: personArgsSchema,
});

/** `account.setAvatarColor`: sets the avatar's hue, or Automatic (FR-11.16). App-only (X-03). */
export const accountSetAvatarColorSchema = z.object({
  mutationId,
  name: z.literal("account.setAvatarColor"),
  args: setAvatarColorArgsSchema,
});

/** `account.setFavorites`: replaces the person's favorite albums, in order (FR-11.16). App-only (X-03). */
export const accountSetFavoritesSchema = z.object({
  mutationId,
  name: z.literal("account.setFavorites"),
  args: setFavoritesArgsSchema,
});

/** `account.setAbout`: sets or clears the About text (FR-11.16). App-only (X-03). */
export const accountSetAboutSchema = z.object({
  mutationId,
  name: z.literal("account.setAbout"),
  args: setAboutArgsSchema,
});

/** `account.setDisplayName`: sets or clears the display name (FR-11.3, TS-34). App-only (X-03). */
export const accountSetDisplayNameSchema = z.object({
  mutationId,
  name: z.literal("account.setDisplayName"),
  args: setDisplayNameArgsSchema,
});
