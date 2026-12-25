// The sync protocol's messages (TS-20–TS-28), shared by the API and every client: the mutation envelope, the
// result the server answers with, the bootstrap snapshot and the change events on the stream. The prototype
// (TON-20) synced albums; folders and lists joined in TON-26 and list entries in TON-27, and each entity type M2
// adds joins these unions.

import { syncedAlbumSchema } from "./albums";
import { containerSchema } from "./containers";
import { fieldValueSchema } from "./field-values";
import { customFieldSchema } from "./fields";
import { uuidv7Time } from "./ids";
import { streamingServices } from "./links";
import { membershipSchema } from "./memberships";
import { failure, outcomeSchema, type Failure } from "./outcomes";
import { positionSchema } from "./positions";
import type { Principal } from "./principals";
import { serviceLinkSchema } from "./service-links";
import { referenceSchema } from "./sharing";
import { trashUnitSchema } from "./trash";
import { accountDefaultsSchema, viewKeySchema, viewPrefsSchema } from "./views";
import { z } from "./zod";

export { mutationSchema, type Mutation, type MutationName } from "./commands";
export * from "./mutation-inputs";
/**
 * How long the server keeps idempotency records and the change log (TS-22, TS-23). A replay of an older mutation
 * is `expired`, and a stream cursor older than the log gets `reset`.
 */
export const syncRetentionMs = 30 * 86_400_000;

/** A guest's mutation, refused before it runs: a link's guests only read (FR-07.11, TS-20). */
export const guestMutationRefusal: Failure = failure(
  "permission_denied",
  "Guests can't change anything.",
);

/** A Read-only connection's mutation, refused before it runs: no mutation is allowed Read-only (FR-10.3). */
export const readOnlyMutationRefusal: Failure = failure(
  "permission_denied",
  "This connection is Read-only, so it can't change anything.",
);

/**
 * Why `principal` can't make any mutation at all, refused before one runs, or undefined: a link's guest, or a
 * Read-only connection. In one place, so no command can miss it, as `trash.recover` once did (DRIFT-101).
 */
export function mutationRefusal(principal: Principal): Failure | undefined {
  if (principal.kind === "guest") return guestMutationRefusal;
  if (principal.kind === "mcp" && principal.mode !== "manage") return readOnlyMutationRefusal;
  return undefined;
}

/** A mutation ID another mutation holds: another account's, or one not claimed by this request (TS-22). */
export const mutationIdInUse: Failure = failure(
  "validation_failed",
  "This mutation ID is already in use.",
  [{ path: "mutationId", message: "Already in use" }],
);

/**
 * `expired` for a mutation too old to be retried (TS-22): made before the retention window, so its record may be
 * gone and it can't be told from a new one. Its time is the one in its UUIDv7, from the client's clock; an ID
 * without one counts as made `now`.
 */
export function mutationTooOld(mutationId: string, now: Date): Failure | undefined {
  const madeAt = uuidv7Time(mutationId) ?? now.getTime();
  if (madeAt >= now.getTime() - syncRetentionMs) return undefined;
  return failure(
    "expired",
    "This change is too old to be retried. Check the saved state and make it again.",
  );
}

/** What `POST /v1/mutations` and `GET /v1/mutations/{id}` answer: the stored outcome, the same on every replay. */
export const mutationResultSchema = z
  .object({ mutationId: z.uuid(), outcome: outcomeSchema })
  .meta({ description: "A mutation's outcome (TS-27)." });
export type MutationResult = z.infer<typeof mutationResultSchema>;

export const changeOps = ["insert", "update", "delete"] as const;
export type ChangeOp = (typeof changeOps)[number];

const uuidPattern = "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}";

/**
 * One committed change, as the stream sends it (TS-23). `seq` counts the account's changes without gaps, so a
 * client that sees a gap knows it missed one. `data` is the whole record after the change; null when deleted.
 */
function changeSchemaFor<V extends z.ZodType, D extends z.ZodType, A extends z.ZodType>(
  view: V,
  defaults: D,
  album: A,
) {
  return z
    .discriminatedUnion("entity", [
      z.object({
        seq: z.int().positive(),
        entity: z.literal("album"),
        id: z.uuid(),
        op: z.enum(changeOps),
        data: album.nullable(),
        mutationId: z.uuid().nullable(),
      }),
      z.object({
        seq: z.int().positive(),
        entity: z.literal("container"),
        id: z.uuid(),
        op: z.enum(changeOps),
        data: containerSchema.nullable(),
        mutationId: z.uuid().nullable(),
      }),
      z.object({
        seq: z.int().positive(),
        entity: z.literal("membership"),
        id: z
          .string()
          .regex(new RegExp(`^${uuidPattern}:${uuidPattern}$`, "i"))
          .meta({
            description: "The list's ID and the album's, joined by a colon.",
          }),
        op: z.enum(changeOps),
        data: membershipSchema.nullable(),
        mutationId: z.uuid().nullable(),
      }),
      z.object({
        seq: z.int().positive(),
        entity: z.literal("link"),
        id: z
          .string()
          .regex(new RegExp(`^${uuidPattern}:(${streamingServices.join("|")})$`, "i"))
          .meta({ description: "The album's ID and the service, joined by a colon." }),
        op: z.enum(changeOps),
        data: serviceLinkSchema.nullable(),
        mutationId: z.uuid().nullable(),
      }),
      z.object({
        seq: z.int().positive(),
        entity: z.literal("field"),
        id: z.uuid(),
        op: z.enum(changeOps),
        data: customFieldSchema.nullable(),
        mutationId: z.uuid().nullable(),
      }),
      z.object({
        seq: z.int().positive(),
        entity: z.literal("fieldValue"),
        id: z
          .string()
          .regex(new RegExp(`^${uuidPattern}:${uuidPattern}$`, "i"))
          .meta({ description: "The album's ID and the field's, joined by a colon." }),
        op: z.enum(changeOps),
        data: fieldValueSchema.nullable(),
        mutationId: z.uuid().nullable(),
      }),
      z.object({
        seq: z.int().positive(),
        entity: z.literal("view"),
        id: viewKeySchema,
        op: z.enum(changeOps),
        data: view.nullable(),
        mutationId: z.uuid().nullable(),
      }),
      z.object({
        seq: z.int().positive(),
        entity: z.literal("position"),
        id: z.string().meta({ description: "The view key and the item's ID, joined by a colon." }),
        op: z.enum(changeOps),
        data: positionSchema.nullable(),
        mutationId: z.uuid().nullable(),
      }),
      z.object({
        seq: z.int().positive(),
        entity: z.literal("trashUnit"),
        id: z.uuid().meta({ description: "The unit's ID." }),
        op: z.enum(changeOps),
        data: trashUnitSchema.nullable(),
        mutationId: z.uuid().nullable(),
      }),
      z.object({
        seq: z.int().positive(),
        entity: z.literal("reference"),
        id: z.uuid().meta({ description: "The shared folder's or list's ID." }),
        op: z.enum(changeOps),
        data: referenceSchema.nullable(),
        mutationId: z.uuid().nullable(),
      }),
      z.object({
        seq: z.int().positive(),
        entity: z.literal("defaults"),
        id: z.uuid().meta({ description: "The account's ID." }),
        op: z.enum(changeOps),
        data: defaults,
        mutationId: z.uuid().nullable(),
      }),
    ])
    .meta({ description: "A committed change on the account's stream (TS-23)." });
}
export const changeSchema = changeSchemaFor(
  viewPrefsSchema,
  accountDefaultsSchema,
  syncedAlbumSchema,
);
export type Change = z.infer<typeof changeSchema>;

/** The owner's collection at `seq` (TS-24): a client then streams from that cursor. */
export const bootstrapSchema = z
  .object({
    seq: z.int().nonnegative(),
    albums: z.array(syncedAlbumSchema),
    containers: z.array(containerSchema),
    memberships: z.array(membershipSchema),
    links: z
      .array(serviceLinkSchema)
      .meta({ description: "The albums' links to the streaming services (FR-06.2)." }),
    fields: z
      .array(customFieldSchema)
      .meta({ description: "The account's custom fields, with their options (FR-03.6)." }),
    fieldValues: z.array(fieldValueSchema).meta({
      description:
        "The fields each album applies, with their values; null is applied-empty (FR-03.7).",
    }),
    views: z.array(viewPrefsSchema).meta({ description: "The person's remembered view choices." }),
    positions: z
      .array(positionSchema)
      .meta({ description: "The person's manual order: one key per arranged item (TS-16)." }),
    defaults: accountDefaultsSchema.meta({
      description:
        "The person's account defaults, DS-44's until they save their own, and where their links open.",
    }),
    trashUnits: z
      .array(trashUnitSchema)
      .meta({ description: "The owner's Trash, unit by unit (FR-01.12, FR-01.13)." }),
    references: z.array(referenceSchema).meta({
      description:
        "The person's Shared with me: the shared folders and lists they keep, newest first (FR-07.13). `GET /v1/shared` gives their names, owners and availability.",
    }),
  })
  .meta({ description: "A snapshot of the account's data at `seq` (TS-24)." });
export type Bootstrap = z.infer<typeof bootstrapSchema>;

// The original TS-09 responses are closed objects. Older clients receive the same sequence of
// changes, with the original presentation fields. The full routes carry personal artwork and Gatefold.
const originalView = viewPrefsSchema
  .omit({
    gatefold: true,
    headerAlbumId: true,
    headerPosition: true,
    headerQuiet: true,
  })
  .meta({ description: "A person's remembered choices for one view (FR-11.7)." });
const originalDefaults = accountDefaultsSchema.omit({ gatefold: true }).meta({
  description: accountDefaultsSchema.meta()?.description ?? "Account defaults",
});
// Both previously published variants closed their album records (TS-09).
const priorAlbum = syncedAlbumSchema.omit({ description: true });
export const fullChangeSchema = changeSchemaFor(viewPrefsSchema, accountDefaultsSchema, priorAlbum);
export const fullBootstrapSchema = bootstrapSchema
  .extend({ albums: z.array(priorAlbum) })
  .meta({ description: "A snapshot of the account's data at `seq` (TS-24)." });
export const originalChangeSchema = changeSchemaFor(originalView, originalDefaults, priorAlbum);
export const originalBootstrapSchema = fullBootstrapSchema
  .extend({
    views: z.array(originalView).meta({ description: "The person's remembered view choices." }),
    defaults: originalDefaults.meta({
      description:
        "The person's account defaults, DS-44's until they save their own, and where their links open.",
    }),
  })
  .meta({ description: "A snapshot of the account's data at `seq` (TS-24)." });

export function priorAlbumRecord<T extends { description?: string | null | undefined }>(album: T) {
  const { description: _description, ...rest } = album;
  return rest;
}

export function fullChange(change: Change): Change {
  return change.entity === "album" && change.data
    ? { ...change, data: priorAlbumRecord(change.data) }
    : change;
}

export function originalChange(change: Change): Change {
  if (change.entity === "view" && change.data)
    return { ...change, data: originalView.parse(change.data) };
  if (change.entity === "defaults") return { ...change, data: originalDefaults.parse(change.data) };
  return fullChange(change);
}

/** Why the stream sent `reset`: the client must bootstrap again before streaming (TS-23). */
export const streamResetReasons = ["cursor_expired", "cursor_unknown"] as const;

/** The `reset` event's data. `cursor_expired`: the log no longer reaches back to the cursor. */
export const streamResetSchema = z.object({ reason: z.enum(streamResetReasons) }).meta({
  description: "The `reset` event: bootstrap again, then stream from the new `seq` (TS-23).",
});
export type StreamReset = z.infer<typeof streamResetSchema>;

/**
 * The `live` event's data: the stream has sent every change up to `seq` that was saved when it connected, and sends
 * each new one as it is saved (TS-23). A client that started from its own copy of the collection is current from here
 * on (TON-288).
 */
export const streamLiveSchema = z.object({ seq: z.int().nonnegative() }).meta({
  description: "The `live` event: the replay is done, and the client is current at `seq` (TS-23).",
});
export type StreamLive = z.infer<typeof streamLiveSchema>;
