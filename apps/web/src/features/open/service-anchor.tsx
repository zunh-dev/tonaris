// A link to an album on a service (FR-06.5, FR-06.6; DS-25, DS-46, TS-43). It opens where the person's link setting
// says (TON-104): the canonical page in a new tab, with no referrer, or the service's app through `appLink()`. A link
// `appLink()` can't read opens its page either way. Guests have no setting, so their links open the pages.

import { useCollectionData } from "@/features/collection/data";
import type { ComponentProps } from "react";

import type { LinkTarget, ServiceLink } from "@tonaris/domain";

import { serviceDestination } from "./app-links";

export type Destination = Pick<ServiceLink, "service" | "url">;

/** Where the person's links open; the web pages outside the workspace. */
export function useLinkTarget(): LinkTarget {
  return useCollectionData().defaults.linkTarget;
}

export function ServiceAnchor({
  link,
  children,
  ...props
}: { link: Destination } & Omit<ComponentProps<"a">, "href" | "target" | "rel">) {
  const destination = serviceDestination(link.url, useLinkTarget());
  return (
    <a {...destination} {...props}>
      {children}
    </a>
  );
}
