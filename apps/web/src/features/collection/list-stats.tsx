import { listDecades } from "@/common/device";
import { ChevronDown } from "lucide-react";
import { useId, useState } from "react";

import { cn } from "@tonaris/ui/lib/utils";

import { useCollectionUi } from "./collection-ui";
import type { listSummary } from "./list-summary";

export function ListStats({
  summary,
  jump,
}: {
  summary: ReturnType<typeof listSummary>;
  jump: (id: string) => void;
}) {
  const { accountId } = useCollectionUi();
  const [expanded, setExpanded] = useState(() => listDecades.read(accountId));
  const id = useId();
  const { total, live, years, decades } = summary;
  const max = decades.reduce((peak, d) => Math.max(peak, d.count), 1);
  if (!total) return null;
  return (
    <section aria-label="List statistics" className="border-t border-subtle">
      <button
        type="button"
        className="grid w-full grid-cols-[1fr_1fr_auto_auto] items-center gap-4 py-3 text-left text-small text-fg-secondary focus-ring-inset"
        aria-expanded={expanded}
        aria-controls={id}
        onClick={() => {
          listDecades.write(accountId, !expanded);
          setExpanded(!expanded);
        }}
      >
        {(
          [
            ["Albums", total],
            ["Live", live],
            ["Years", years],
          ] as const
        ).map(([label, value]) => (
          <span key={label} className="flex flex-col gap-1">
            <span className="list-stat-value">{value}</span>
            {label}
          </span>
        ))}
        <ChevronDown
          aria-hidden
          size={16}
          className={cn("motion-safe:transition-transform", expanded && "rotate-180")}
        />
      </button>
      <div id={id} hidden={!expanded}>
        <div className="flex items-center justify-between gap-1 text-small font-medium">
          Albums by decade
        </div>
        <div className="flex overflow-x-auto pt-1">
          {decades.map(({ start, count, firstId }) => {
            const label = `Jump to the ${start}s, ${count} ${count === 1 ? "album" : "albums"}`;
            return (
              <button
                type="button"
                key={start}
                title={label}
                className="group flex min-w-12 flex-1 flex-col items-center justify-end gap-1 rounded-md py-1 text-small tabular-nums focus-ring-inset hover:bg-hover"
                onClick={() => jump(firstId)}
              >
                <span>
                  {count}
                  <span className="sr-only"> {count === 1 ? "album" : "albums"}. Jump to the </span>
                </span>
                <span
                  className="w-2/3 max-w-7 rounded-t-sm bg-fg-secondary group-hover:bg-fg-primary"
                  style={{ height: Math.max(1, (42 * count) / max) }}
                />
                <span className="text-fg-secondary">{start}s</span>
              </button>
            );
          })}
        </div>
      </div>
    </section>
  );
}
