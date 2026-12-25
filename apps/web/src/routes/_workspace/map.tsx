import { CollectionMap } from "@/features/collection/collection-map";
import { uuidSearch } from "@/search";
import { createFileRoute } from "@tanstack/react-router";

import mapStyles from "@/features/collection/collection-map.css?url";

const folderSearch = uuidSearch("folder");

export const Route = createFileRoute("/_workspace/map")({
  validateSearch: folderSearch,
  head: () => ({
    links: [{ rel: "stylesheet", href: mapStyles }],
    meta: [{ title: "Collection map · Tonaris" }],
  }),
  component: MapView,
});

function MapView() {
  const { account } = Route.useRouteContext();
  const { folder } = Route.useSearch();
  return <CollectionMap key={account.id} account={account} folderId={folder} />;
}
