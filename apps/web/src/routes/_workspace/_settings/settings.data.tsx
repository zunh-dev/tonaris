// Settings → Data (DS-92, DS-96, DS-98): the album usage meter, and downloading your data (TON-89).

import { DataExport } from "@/features/export/data-export";
import { UsageMeter } from "@/features/settings/usage";
import { createFileRoute, Link } from "@tanstack/react-router";

export const Route = createFileRoute("/_workspace/_settings/settings/data")({
  staticData: { title: "Data" },
  head: () => ({ meta: [{ title: "Data · Tonaris" }] }),
  component: Data,
});

function Data() {
  return (
    <div className="flex max-w-2xl flex-col gap-6 p-6">
      <section aria-labelledby="usage" className="flex flex-col gap-3">
        <h2 id="usage" className="text-title text-fg-primary">
          Usage
        </h2>
        <UsageMeter />
      </section>
      <DataExport />
      <section aria-labelledby="history" className="flex flex-col gap-3">
        <h2 id="history" className="text-title text-fg-primary">
          Recent changes
        </h2>
        <p className="text-fg-secondary">
          See how your collection looked yesterday or undo selected changes from the last 30 days.
        </p>
        <Link to="/history" className="w-fit text-fg-primary underline">
          Collection history
        </Link>
      </section>
    </div>
  );
}
