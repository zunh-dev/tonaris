// Review proposed AI edits before saving them (FR-10.10, DRIFT-129, DRIFT-130).
// Extracted from `routes/proposals.$id.tsx` so decision writes use `sendOnlineWrite` (10 s timeout), errors use
// `unreachable`, and phone checkboxes and controls meet DS-15's 44 px target.

import { api } from "@/api";
import { sendOnlineWrite } from "@/common/online-write";
import { SignInCard, signInTitleId } from "@/features/account/sign-in-card";
import { unreachable } from "@/features/sync/problems";
import { Link, useNavigate } from "@tanstack/react-router";
import { useEffect, useState } from "react";

import { selectionValid, type Proposal, type ProposalDecision } from "@tonaris/domain";
import { Button } from "@tonaris/ui/components/button";

export function ProposalReview({ id }: { id: string }) {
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
      if (alive) setError(unreachable);
    });
    return () => {
      alive = false;
    };
  }, [id, navigate]);
  const pending = draft?.state === "pending";
  async function decide(choice: ProposalDecision) {
    setBusy(true);
    setError("");
    const answer = await sendOnlineWrite(
      (options) => api.v1.proposals({ id }).decision.post(choice, options),
      "A selected edit or its prerequisite is unavailable. Check your selection and try again.",
    );
    if (answer.status === "ok") {
      setDraft(answer.data);
    } else if (answer.status === "refused") {
      if (answer.httpStatus === 404 || answer.httpStatus === 401) {
        setDraft(undefined);
        setError("This proposal has expired or is unavailable.");
      } else {
        setError(answer.detail);
      }
    } else {
      setError("Couldn’t confirm the decision. Reload to check the result.");
    }
    setBusy(false);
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
                className="max-md:h-11"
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
                <label className="flex cursor-pointer items-start gap-3 text-fg-primary max-md:min-h-11 max-md:items-center">
                  {pending && (
                    <span className="inline-flex shrink-0 items-center justify-center max-md:size-11">
                      <input
                        type="checkbox"
                        className="mt-1 size-4 shrink-0 accent-accent-solid max-md:mt-0 max-md:size-5"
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
                    </span>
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
                className="max-md:h-11"
                variant="primary"
                size="lg"
                disabled={busy || !selectionValid(draft.items, selected)}
                onClick={() => void decide({ decision: "apply", selected })}
              >
                Apply selected ({selected.length})
              </Button>
              <Button
                className="max-md:h-11"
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
      <Link
        className="inline-flex items-center text-fg-secondary underline max-md:min-h-11"
        to="/c"
      >
        Back to collection
      </Link>
    </SignInCard>
  );
}
