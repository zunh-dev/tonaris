import { api } from "@/api";
import { SignInCard, signInTitleId } from "@/features/account/sign-in-card";
import { createFileRoute, Link, useNavigate } from "@tanstack/react-router";
import { useEffect, useState } from "react";

import { selectionValid, type Proposal, type ProposalDecision } from "@tonaris/domain";
import { Button } from "@tonaris/ui/components/button";

export const Route = createFileRoute("/proposals/$id")({
  head: () => ({ meta: [{ title: "Review proposed changes · Tonaris" }] }),
  component: ProposalPage,
});

function ProposalPage() {
  const { id } = Route.useParams();
  return <Review key={id} id={id} />;
}

function Review({ id }: { id: string }) {
  const navigate = useNavigate();
  const [draft, setDraft] = useState<Proposal>();
  const [selected, setSelected] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    let alive = true;
    async function load() {
      const { data, status } = await api.v1.proposals({ id }).get();
      if (!alive) return;
      if (data) setDraft(data);
      else if (status === 401)
        await navigate({ to: "/sign-in", search: { redirect: `/proposals/${id}` } });
      else setError("This proposal has expired or is unavailable.");
    }
    void load().catch(() => {
      if (alive) setError("Couldn’t load the proposal. Reload to try again.");
    });
    return () => {
      alive = false;
    };
  }, [id, navigate]);
  const pending = draft?.state === "pending";
  async function decide(choice: ProposalDecision) {
    setBusy(true);
    setError("");
    try {
      const { data, status } = await api.v1.proposals({ id }).decision.post(choice);
      if (data) setDraft(data);
      else if (status === 422)
        setError(
          "A selected edit or its prerequisite is unavailable. Check your selection and try again.",
        );
      else if (status === 404 || status === 401) {
        setDraft(undefined);
        setError("This proposal has expired or is unavailable.");
      } else setError("Couldn’t confirm the decision. Reload to check the result.");
    } catch {
      setError("Couldn’t confirm the decision. Reload to check the result.");
    } finally {
      setBusy(false);
    }
  }
  return (
    <SignInCard>
      <h1 id={signInTitleId} className="text-fg-primary">
        Review proposed changes
      </h1>
      {error && <p role="alert">{error}</p>}
      {!draft && !error && <output>Loading proposal…</output>}
      {draft && (
        <>
          <p className="wrap-anywhere text-fg-secondary">
            <bdi>{draft.clientName ?? "An AI client"}</bdi> proposed these edits. People with access
            can see changes you save.
          </p>
          {pending ? (
            <>
              <p>Expires {new Date(draft.expiresAt).toLocaleString()}</p>
              <Button
                disabled={busy}
                onClick={() =>
                  setSelected(
                    selected.length === draft.items.length ? [] : draft.items.map((_, i) => i + 1),
                  )
                }
              >
                {selected.length === draft.items.length ? "Clear selection" : "Select all"}
              </Button>
            </>
          ) : (
            <output>{draft.state === "finished" ? "Review complete" : "Proposal discarded"}</output>
          )}
          <ol className="flex flex-col gap-3">
            {draft.items.map((item, i) => (
              <li
                key={item.id}
                className="rounded-lg border border-subtle bg-raised p-3 wrap-anywhere"
              >
                <label className="flex items-start gap-2 text-fg-primary">
                  {pending && (
                    <input
                      type="checkbox"
                      className="mt-1 shrink-0"
                      disabled={busy}
                      checked={selected.includes(i + 1)}
                      onChange={(event) =>
                        setSelected(
                          event.target.checked
                            ? [...selected, i + 1]
                            : selected.filter((n) => n !== i + 1),
                        )
                      }
                    />
                  )}
                  <span>
                    {i + 1}. <bdi>{item.target}</bdi>
                    {item.details.map((detail) => (
                      <span className="block whitespace-pre-wrap text-fg-secondary" key={detail}>
                        {detail}
                      </span>
                    ))}
                    {item.after.length > 0 && (
                      <span className="block">Requires {item.after.join(", ")}</span>
                    )}
                  </span>
                </label>
                {item.outcome && <p className="mt-2 text-fg-primary">{item.outcome}</p>}
              </li>
            ))}
          </ol>
          {pending && (
            <>
              {selected.length > 0 && !selectionValid(draft.items, selected) && (
                <output>Select the required earlier edits too.</output>
              )}
              <Button
                variant="primary"
                size="lg"
                disabled={busy || !selectionValid(draft.items, selected)}
                onClick={() => void decide({ decision: "apply", selected })}
              >
                Apply selected ({selected.length})
              </Button>
              <Button
                disabled={busy}
                size="lg"
                onClick={() => void decide({ decision: "discard" })}
              >
                Discard proposal
              </Button>
            </>
          )}
        </>
      )}
      <Link className="text-fg-secondary underline" to="/c">
        Back to collection
      </Link>
    </SignInCard>
  );
}
