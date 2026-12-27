import { ProposalReview } from "@/features/proposals/proposal-review";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/proposals/$id")({
  head: () => ({ meta: [{ title: "Review proposed changes · Tonaris" }] }),
  component: ProposalPage,
});

function ProposalPage() {
  const { id } = Route.useParams();
  return <ProposalReview key={id} id={id} />;
}
