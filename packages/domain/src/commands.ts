// The commands a mutation runs (TS-20 step 4): authorization, invariants and field-level compare-and-set
// (TS-21), against a store the database layer implements inside the owner's write transaction (TS-02).
// A command decides; it never commits. Rejections change nothing (X-05). Each aggregate's commands live in its own
// module; `runCommand` sends every mutation to its command.

import { importAlbum } from "./album-import";
import { createAlbum, describeAlbum, setArtwork, updateAlbum, type Album } from "./albums";
import { captureAlbum, type CaptureSource } from "./capture";
import type { CollectionStore } from "./collection-store";
import {
  colorContainer,
  createContainer,
  describeContainer,
  iconContainer,
  moveContainer,
  renameContainer,
  type Container,
} from "./containers";
import { deleteField } from "./field-deletion";
import {
  addFieldOption,
  changeFieldType,
  removeFieldOption,
  renameFieldOption,
} from "./field-options";
import { applyField, removeField, setFieldValue, type FieldValue } from "./field-values";
import { createField, renameField, type CustomField } from "./fields";
import { addMembership, removeMembership, type Membership } from "./memberships";
import * as input from "./mutation-inputs";
import type { Outcome } from "./outcomes";
import { removePerson, revokePerson } from "./people";
import { setOrder, type Position } from "./positions";
import type { Principal } from "./principals";
import { setAbout, setAvatarColor, setFavorites } from "./profiles";
import { removeLink, setLink, type PreparedLink, type ServiceLink } from "./service-links";
import { copyShare } from "./share-copy";
import {
  acceptInvitation,
  declineInvitation,
  inviteToShare,
  leaveShare,
  removeReference,
  resendInvitation,
  revokeGrant,
  saveLink,
  setDisplayName,
  setGrantRole,
  setShareLink,
  type Reference,
} from "./sharing";
import type { ChangeOp } from "./sync";
import { deleteAlbum, deleteContainer, purgeUnits, recoverUnit, type TrashUnit } from "./trash";
import {
  setDefaults,
  setHiddenServices,
  setServiceOrder,
  setLinkTarget,
  setView,
  type AccountDefaults,
  containerOfView,
  type ViewPrefs,
} from "./views";
import { z } from "./zod";

/** A change for the account's log; the database layer gives it its `seq`. */
export type ChangeInput =
  | { entity: "album"; id: string; op: ChangeOp; data: Album | null }
  | { entity: "container"; id: string; op: ChangeOp; data: Container | null }
  | { entity: "membership"; id: string; op: ChangeOp; data: Membership | null }
  | { entity: "link"; id: string; op: ChangeOp; data: ServiceLink | null }
  | { entity: "field"; id: string; op: ChangeOp; data: CustomField | null }
  | { entity: "fieldValue"; id: string; op: ChangeOp; data: FieldValue | null }
  | { entity: "view"; id: string; op: ChangeOp; data: ViewPrefs | null }
  | { entity: "defaults"; id: string; op: ChangeOp; data: AccountDefaults }
  | { entity: "position"; id: string; op: ChangeOp; data: Position | null }
  | { entity: "trashUnit"; id: string; op: ChangeOp; data: TrashUnit | null }
  | { entity: "reference"; id: string; op: ChangeOp; data: Reference | null };

/** `result` is what the mutation reports in its `confirmed` outcome, if anything, such as `MembershipAddResult`. */
export type CommandResult =
  | { status: "applied"; changes: ChangeInput[]; result?: unknown }
  | Extract<Outcome, { status: "failed" | "conflict" | "needs_input" }>;

/**
 * `now` is the time a command records, such as when an album joined a list; the current time if absent. `capture`
 * is what the API found for an `album.capture` before the lock, and `link` how it read a `link.set`'s or an
 * `album.import`'s URL.
 */
export type CommandContext = {
  principal: Principal;
  store: CollectionStore;
  now?: Date;
  capture?: CaptureSource;
  link?: PreparedLink;
  /** For `share.setLink` turning a link on: its token's hash, prepared with the server's secret (TS-32). */
  shareLink?: { hash: Uint8Array };
  /**
   * The account whose write lock the change holds, when it was chosen without the record the mutation names, which
   * didn't exist yet (TS-20). Content of another's collection that appeared meanwhile is refused with
   * `lockedElsewhere`, and the database runs the change again under that collection's lock (TON-199).
   */
  lockedGuess?: string;
};

// Only envelopes have a literal name. Keep the union's order stable for OpenAPI (TS-09).
type Schema = Extract<
  (typeof input)[keyof typeof input],
  z.ZodType<{ name: string; mutationId: string; args: unknown }>
>;
export type Mutation = z.infer<Schema>;
export type MutationName = Mutation["name"];
type MutationOf = { [M in Mutation as M["name"]]: M };
type Definition<M extends Mutation> = {
  schema: Extract<Schema, z.ZodType<M>>;
  run: (mutation: M, context: CommandContext) => Promise<CommandResult>;
  target: (args: M["args"]) => MutationTarget | undefined;
  creates: (args: M["args"]) => readonly string[];
  references: (args: M["args"]) => readonly (string | null)[];
  /** Rebuild a rejected change only on request. Online dialogs handle their own refusals. */
  retry: M extends { base: unknown } ? "freshBase" : "recheck" | "online";
};
type Definitions = { [N in MutationName]: Definition<MutationOf[N]> };
/** What a mutation names whose owner it changes (FR-07.19): a folder or list, an album, or a Trash unit. */
export type MutationTarget = { kind: "container" | "album" | "unit"; id: string };

/** A folder or list a mutation names, if it names one. */
const container = (id: string | null | undefined): MutationTarget | undefined =>
  id === null || id === undefined ? undefined : { kind: "container", id };
const album = (id: string): MutationTarget => ({ kind: "album", id });

const own = () => undefined;
const none = () => [];
const byId = ({ id }: { id: string }) => [id];

/** The target selects the owner's lock (TS-20). A capture or import can reuse
 * an existing album. Its proposed ID is only referenced when it is created.
 * Deletion creates a Trash unit which a subsequent recovery can depend on. */
const definitions = {
  "album.create": {
    schema: input.albumCreateSchema,
    run: ({ args }, context) => createAlbum(args, context),
    target: (args) => container(args.listId),
    creates: byId,
    references: (args) => [args.listId ?? null],
    retry: "recheck",
  },
  "album.update": {
    schema: input.albumUpdateSchema,
    run: ({ args, base }, context) => updateAlbum(args, base, context),
    target: (args) => album(args.id),
    creates: none,
    references: byId,
    retry: "freshBase",
  },
  "album.setArtwork": {
    schema: input.albumSetArtworkSchema,
    run: ({ args, base }, context) => setArtwork(args, base, context),
    target: (args) => album(args.id),
    creates: none,
    references: byId,
    retry: "freshBase",
  },
  "album.describe": {
    schema: input.albumDescribeSchema,
    run: ({ args, base }, context) => describeAlbum(args, base, context),
    target: (args) => album(args.id),
    creates: none,
    references: byId,
    retry: "freshBase",
  },
  "album.capture": {
    schema: input.albumCaptureSchema,
    run: ({ args }, context) => captureAlbum(args, context.capture, context),
    target: (args) => container(args.listId),
    creates: (args) => [args.albumId],
    references: (args) => [args.listId],
    retry: "recheck",
  },
  "album.import": {
    schema: input.albumImportSchema,
    run: ({ args }, context) => importAlbum(args, context),
    target: (args) => container(args.listId),
    creates: (args) => [args.albumId],
    references: (args) => [args.listId],
    retry: "recheck",
  },
  "field.create": {
    schema: input.fieldCreateSchema,
    run: ({ args }, context) => createField(args, context),
    target: own,
    creates: (args) => [args.id, ...args.options.map((option) => option.id)],
    references: none,
    retry: "recheck",
  },
  "field.rename": {
    schema: input.fieldRenameSchema,
    run: ({ args, base }, context) => renameField(args, base, context),
    target: own,
    creates: none,
    references: byId,
    retry: "freshBase",
  },
  "fieldValue.apply": {
    schema: input.fieldValueApplySchema,
    run: ({ args }, context) => applyField(args, context),
    target: (args) => album(args.albumId),
    creates: none,
    references: (args) => [args.albumId, args.fieldId],
    retry: "recheck",
  },
  "fieldValue.set": {
    schema: input.fieldValueSetSchema,
    run: ({ args, base }, context) => setFieldValue(args, base, context),
    target: (args) => album(args.albumId),
    creates: none,
    references: (args) => [args.albumId, args.fieldId],
    retry: "freshBase",
  },
  "fieldValue.remove": {
    schema: input.fieldValueRemoveSchema,
    run: ({ args }, context) => removeField(args, context),
    target: (args) => album(args.albumId),
    creates: none,
    references: (args) => [args.albumId, args.fieldId],
    retry: "recheck",
  },
  "field.changeType": {
    schema: input.fieldChangeTypeSchema,
    run: ({ args, base }, context) => changeFieldType(args, base, context),
    target: own,
    creates: none,
    references: byId,
    retry: "freshBase",
  },
  "field.addOption": {
    schema: input.fieldAddOptionSchema,
    run: ({ args }, context) => addFieldOption(args, context),
    target: own,
    creates: byId,
    references: (args) => [args.fieldId],
    retry: "recheck",
  },
  "field.renameOption": {
    schema: input.fieldRenameOptionSchema,
    run: ({ args, base }, context) => renameFieldOption(args, base, context),
    target: own,
    creates: none,
    references: (args) => [args.fieldId, args.optionId],
    retry: "freshBase",
  },
  "field.removeOption": {
    schema: input.fieldRemoveOptionSchema,
    run: ({ args }, context) => removeFieldOption(args, context),
    target: own,
    creates: none,
    references: (args) => [args.fieldId, args.optionId],
    retry: "recheck",
  },
  "field.delete": {
    schema: input.fieldDeleteSchema,
    run: ({ args }, context) => deleteField(args, context),
    target: own,
    creates: none,
    references: byId,
    retry: "recheck",
  },
  "container.create": {
    schema: input.containerCreateSchema,
    run: ({ args }, context) => createContainer(args, context),
    target: (args) => container(args.parentId),
    creates: byId,
    references: (args) => [args.parentId],
    retry: "recheck",
  },
  "container.rename": {
    schema: input.containerRenameSchema,
    run: ({ args, base }, context) => renameContainer(args, base, context),
    target: (args) => container(args.id),
    creates: none,
    references: byId,
    retry: "freshBase",
  },
  "container.move": {
    schema: input.containerMoveSchema,
    run: ({ args, base }, context) => moveContainer(args, base, context),
    target: (args) => container(args.id),
    creates: none,
    references: (args) => [args.id, args.parentId],
    retry: "freshBase",
  },
  "container.describe": {
    schema: input.containerDescribeSchema,
    run: ({ args, base }, context) => describeContainer(args, base, context),
    target: (args) => container(args.id),
    creates: none,
    references: byId,
    retry: "freshBase",
  },
  "container.delete": {
    schema: input.containerDeleteSchema,
    run: ({ args }, context) => deleteContainer(args, context),
    target: (args) => container(args.id),
    creates: (args) => [args.unitId],
    references: byId,
    retry: "recheck",
  },
  "trash.recover": {
    schema: input.trashRecoverSchema,
    run: ({ args }, context) => recoverUnit(args, context),
    target: (args) => ({ kind: "unit", id: args.unitId }),
    creates: none,
    references: (args) => [args.unitId, args.parentId ?? null],
    retry: "recheck",
  },
  "album.delete": {
    schema: input.albumDeleteSchema,
    run: ({ args }, context) => deleteAlbum(args, context),
    target: (args) => album(args.id),
    creates: (args) => [args.unitId],
    references: byId,
    retry: "recheck",
  },
  "trash.purge": {
    schema: input.trashPurgeSchema,
    run: ({ args }, context) => purgeUnits(args, context),
    target: own,
    creates: none,
    references: (args) => args.unitIds,
    retry: "recheck",
  },
  "membership.add": {
    schema: input.membershipAddSchema,
    run: ({ args }, context) => addMembership(args, context),
    target: (args) => container(args.listId),
    creates: none,
    references: (args) => [args.listId, args.albumId],
    retry: "recheck",
  },
  "membership.remove": {
    schema: input.membershipRemoveSchema,
    run: ({ args }, context) => removeMembership(args, context),
    target: (args) => container(args.listId),
    creates: none,
    references: (args) => [args.listId, args.albumId],
    retry: "recheck",
  },
  "link.set": {
    schema: input.linkSetSchema,
    run: ({ args, base }, context) => setLink(args, base, context),
    target: (args) => album(args.albumId),
    creates: none,
    references: (args) => [args.albumId],
    retry: "freshBase",
  },
  "link.remove": {
    schema: input.linkRemoveSchema,
    run: ({ args, base }, context) => removeLink(args, base, context),
    target: (args) => album(args.albumId),
    creates: none,
    references: (args) => [args.albumId],
    retry: "freshBase",
  },
  "view.set": {
    schema: input.viewSetSchema,
    run: ({ args, base }, context) => setView(args, base, context),
    target: own,
    creates: none,
    references: (args) => [containerOfView(args.viewKey) ?? null],
    retry: "freshBase",
  },
  "defaults.set": {
    schema: input.defaultsSetSchema,
    run: ({ args, base }, context) => setDefaults(args, base, context),
    target: own,
    creates: none,
    references: none,
    retry: "freshBase",
  },
  "order.set": {
    schema: input.orderSetSchema,
    run: ({ args, base }, context) => setOrder(args, base, context),
    target: own,
    creates: none,
    references: (args) => [containerOfView(args.viewKey) ?? null, ...Object.keys(args.keys)],
    retry: "freshBase",
  },
  "share.invite": {
    schema: input.shareInviteSchema,
    run: ({ args }, context) => inviteToShare(args, context),
    target: own,
    creates: none,
    references: (args) => [args.containerId],
    retry: "online",
  },
  "share.setLink": {
    schema: input.shareSetLinkSchema,
    run: ({ args }, context) => setShareLink(args, context),
    target: own,
    creates: none,
    references: (args) => [args.containerId],
    retry: "online",
  },
  "account.setDisplayName": {
    schema: input.accountSetDisplayNameSchema,
    run: ({ args }, context) => setDisplayName(args, context),
    target: own,
    creates: none,
    references: none,
    retry: "online",
  },
  "share.resendInvitation": {
    schema: input.shareResendInvitationSchema,
    run: ({ args }, context) => resendInvitation(args, context),
    target: own,
    creates: none,
    references: (args) => [args.grantId],
    retry: "online",
  },
  "share.accept": {
    schema: input.shareAcceptSchema,
    run: ({ args }, context) => acceptInvitation(args, context),
    target: own,
    creates: none,
    references: (args) => [args.grantId],
    retry: "online",
  },
  "share.decline": {
    schema: input.shareDeclineSchema,
    run: ({ args }, context) => declineInvitation(args, context),
    target: own,
    creates: none,
    references: (args) => [args.grantId],
    retry: "online",
  },
  "share.leave": {
    schema: input.shareLeaveSchema,
    run: ({ args }, context) => leaveShare(args, context),
    target: own,
    creates: none,
    references: (args) => [args.containerId],
    retry: "online",
  },
  "share.revoke": {
    schema: input.shareRevokeSchema,
    run: ({ args }, context) => revokeGrant(args, context),
    target: own,
    creates: none,
    references: (args) => [args.grantId],
    retry: "online",
  },
  "share.saveLink": {
    schema: input.shareSaveLinkSchema,
    run: ({ args }, context) => saveLink(args, context),
    target: own,
    creates: none,
    references: none,
    retry: "online",
  },
  "share.removeReference": {
    schema: input.shareRemoveReferenceSchema,
    run: ({ args }, context) => removeReference(args, context),
    target: own,
    creates: none,
    references: (args) => [args.containerId],
    retry: "online",
  },
  "defaults.setLinkTarget": {
    schema: input.defaultsSetLinkTargetSchema,
    run: ({ args, base }, context) => setLinkTarget(args, base, context),
    target: own,
    creates: none,
    references: none,
    retry: "freshBase",
  },
  "defaults.setHiddenServices": {
    schema: input.defaultsSetHiddenServicesSchema,
    run: ({ args, base }, context) => setHiddenServices(args, base, context),
    target: own,
    creates: none,
    references: none,
    retry: "freshBase",
  },
  "container.setColor": {
    schema: input.containerSetColorSchema,
    run: ({ args, base }, context) => colorContainer(args, base, context),
    target: (args) => container(args.id),
    creates: none,
    references: byId,
    retry: "freshBase",
  },
  "share.setRole": {
    schema: input.shareSetRoleSchema,
    run: ({ args }, context) => setGrantRole(args, context),
    target: own,
    creates: none,
    references: (args) => [args.grantId],
    retry: "online",
  },
  "share.copy": {
    schema: input.shareCopySchema,
    run: ({ args }, context) => copyShare(args, context),
    target: own,
    creates: (args) => [args.copyId],
    references: (args) => [args.parentId],
    retry: "online",
  },
  "defaults.setServiceOrder": {
    schema: input.defaultsSetServiceOrderSchema,
    run: ({ args, base }, context) => setServiceOrder(args, base, context),
    target: own,
    creates: none,
    references: none,
    retry: "freshBase",
  },
  "share.revokePerson": {
    schema: input.shareRevokePersonSchema,
    run: ({ args }, context) => revokePerson(args, context),
    target: own,
    creates: none,
    references: (args) => [args.personId],
    retry: "online",
  },
  "people.remove": {
    schema: input.peopleRemoveSchema,
    run: ({ args }, context) => removePerson(args, context),
    target: own,
    creates: none,
    references: (args) => [args.personId],
    retry: "online",
  },
  "account.setAvatarColor": {
    schema: input.accountSetAvatarColorSchema,
    run: ({ args }, context) => setAvatarColor(args, context),
    target: own,
    creates: none,
    references: none,
    retry: "online",
  },
  "account.setAbout": {
    schema: input.accountSetAboutSchema,
    run: ({ args }, context) => setAbout(args, context),
    target: own,
    creates: none,
    references: none,
    retry: "online",
  },
  "account.setFavorites": {
    schema: input.accountSetFavoritesSchema,
    run: ({ args }, context) => setFavorites(args, context),
    target: own,
    creates: none,
    references: none,
    retry: "online",
  },
  "container.setIcon": {
    schema: input.containerSetIconSchema,
    run: ({ args, base }, context) => iconContainer(args, base, context),
    target: (args) => container(args.id),
    creates: none,
    references: byId,
    retry: "freshBase",
  },
} satisfies Definitions;

const [first, ...rest] = Object.values(definitions).map((entry) => entry.schema);
if (!first) throw new Error("Missing mutation definitions");
export const mutationSchema = z
  .discriminatedUnion("name", [first, ...rest])
  .meta({ description: "A mutation envelope (TS-20)." });
export const mutationNames: readonly string[] = Object.keys(definitions);

type OnlineName = {
  [N in MutationName]: (typeof definitions)[N]["retry"] extends "online" ? N : never;
}[MutationName];

export type ResubmittableMutation = Exclude<Mutation, { name: OnlineName }>;

export function canResubmit(mutation: Mutation): mutation is ResubmittableMutation {
  return definitions[mutation.name].retry !== "online";
}

function definition<N extends MutationName>(name: N): Definitions[N] {
  return definitions[name];
}

export function mutationTarget<N extends MutationName>(
  mutation: MutationOf[N] & { name: N },
): MutationTarget | undefined {
  return definition(mutation.name).target(mutation.args);
}

export function runCommand<N extends MutationName>(
  mutation: MutationOf[N] & { name: N },
  context: CommandContext,
): Promise<CommandResult> {
  return definition(mutation.name).run(mutation, context);
}

function records<N extends MutationName>(mutation: MutationOf[N] & { name: N }) {
  const entry = definition(mutation.name);
  return { creates: entry.creates(mutation.args), references: entry.references(mutation.args) };
}

/** Each write's prerequisites among the earlier writes of `mutations`, as `dependsOn`; undefined for none. */
export function dependenciesOf(mutations: readonly Mutation[]): (string[] | undefined)[] {
  const creators = new Map<string, string>();
  return mutations.map((mutation) => {
    const { creates, references } = records(mutation);
    const dependsOn = [
      ...new Set(
        references.flatMap((id) => {
          const creator = id === null ? undefined : creators.get(id);
          return creator ? [creator] : [];
        }),
      ),
    ];
    for (const id of creates) {
      if (!creators.has(id)) creators.set(id, mutation.mutationId);
    }
    return dependsOn.length > 0 ? dependsOn : undefined;
  });
}
