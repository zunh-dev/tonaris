import { PageHeader } from "@/common/page-header";
import { pageScroll } from "@/common/page-scroll";
import { Link } from "@tanstack/react-router";
import { createContext, useContext, type ReactNode } from "react";

import { ChronologyYear } from "./chronology-year";
import type { Opening } from "./opening";

export const OpeningContext = createContext<Opening | undefined>(undefined);

export function OpeningView({ pathname, children }: { pathname: string; children: ReactNode }) {
  const opening = useContext(OpeningContext);
  if (!opening || opening.path !== pathname) return children;
  return (
    <section
      aria-busy="true"
      aria-label="Opening collection"
      className="flex min-h-0 flex-1 flex-col"
    >
      <PageHeader title={opening.title} />
      <p className="px-4 py-2 text-small text-fg-secondary">Opening the rest of your collection…</p>
      <ul {...pageScroll("view")} className="min-h-0 flex-1 overflow-y-auto px-4">
        {opening.rows.map((item) => {
          const content = (
            <>
              <span className="truncate text-fg-primary">{item.title}</span>
              <span className="truncate text-small text-fg-secondary">
                {item.subtitle}
                {item.album && (
                  <>
                    {" "}
                    · <ChronologyYear album={item.album} />
                  </>
                )}
              </span>
            </>
          );
          const style = "flex flex-col rounded-md px-2 py-1.5 hover:bg-hover focus-ring";
          return (
            <li key={item.id}>
              {item.kind === "folder" ? (
                <Link className={style} to="/f/$folderId" params={{ folderId: item.id }}>
                  {content}
                </Link>
              ) : item.kind === "list" ? (
                <Link className={style} to="/l/$listId" params={{ listId: item.id }}>
                  {content}
                </Link>
              ) : (
                <Link className={style} to="/a/$albumId" params={{ albumId: item.id }}>
                  {content}
                </Link>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
