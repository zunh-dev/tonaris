// Shared active album and container target lookups for an owner (DRIFT-128).
// Used by proposals and private collection history so both filter Trash and open grant statuses the same way.

import { and, eq, inArray, isNull, sql } from "drizzle-orm";

import { openGrantStatuses } from "@tonaris/domain";

import type { Transaction } from "./client";
import { albums, containers, shareGrants, shareLinks } from "./schema";

export type OwnerTargetAlbum = { id: string; artist: string; title: string };
export type OwnerTargetContainer = {
  id: string;
  kind: "folder" | "list";
  name: string;
  parentId: string | null;
};

const nodeColumns = {
  id: containers.id,
  kind: containers.kind,
  name: containers.name,
  parentId: containers.parentId,
};

export async function ownerTargetAlbums(
  tx: Transaction,
  owner: string,
  albumIds: readonly string[],
): Promise<OwnerTargetAlbum[]> {
  if (albumIds.length === 0) return [];
  return tx
    .select({ id: albums.id, artist: albums.artistCredit, title: albums.title })
    .from(albums)
    .where(
      and(eq(albums.ownerId, owner), isNull(albums.trashedAt), inArray(albums.id, [...albumIds])),
    );
}

export async function ownerTargetContainers(
  tx: Transaction,
  owner: string,
): Promise<OwnerTargetContainer[]> {
  return tx
    .select(nodeColumns)
    .from(containers)
    .where(and(eq(containers.ownerId, owner), isNull(containers.trashedAt)));
}

export async function ownerTargetContainersWithSharing(
  tx: Transaction,
  owner: string,
): Promise<(OwnerTargetContainer & { shared: boolean })[]> {
  return tx
    .select({
      ...nodeColumns,
      shared: sql<boolean>`exists(select 1 from ${shareLinks} l
        where l.container_id = ${containers}.id and l.revoked_at is null)
        or exists(select 1 from ${shareGrants} g
        where g.container_id = ${containers}.id and g.status in (${sql.join(
          openGrantStatuses.map((status) => sql`${status}`),
          sql`, `,
        )}))`,
    })
    .from(containers)
    .where(and(eq(containers.ownerId, owner), isNull(containers.trashedAt)));
}
