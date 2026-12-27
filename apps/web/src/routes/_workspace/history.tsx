import { CollectionHistory } from "@/features/history/collection-history";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_workspace/history")({
  head: () => ({ meta: [{ title: "Collection history · Tonaris" }] }),
  component: CollectionHistory,
});
