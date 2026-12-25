import { PageHeader, toCollection } from "@/common/page-header";
import { CollectionMap } from "@/features/collection/collection-map";
import { createFileRoute } from "@tanstack/react-router";

import mapStyles from "@/features/collection/collection-map.css?url";

export const Route = createFileRoute("/_workspace/map")({
  head: () => ({
    links: [{ rel: "stylesheet", href: mapStyles }],
    meta: [{ title: "Collection map · Tonaris" }],
  }),
  component: MapView,
});

function MapView() {
  const { account } = Route.useRouteContext();
  return (
    <>
      <PageHeader title="Collection map" path={[toCollection]} />
      <CollectionMap key={account.id} account={account} />
    </>
  );
}
