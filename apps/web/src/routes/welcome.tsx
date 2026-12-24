// `/welcome` (TON-155, DS-120): the landing page, public and rendered on the server, where a signed-out visit to `/`
// arrives (src/start.ts, routes/_workspace.tsx).

import { LandingPage, pages } from "@/features/landing/landing-page";
import { createFileRoute } from "@tanstack/react-router";

import { servicesSentence } from "@tonaris/domain";

import publicStyles from "@/features/landing/public.css?url";

const description = `Paste a link from ${servicesSentence("or")} and Tonaris fills in the album. Folders within folders, AI agents through MCP, sharing and an export that is always yours.`;

export const Route = createFileRoute("/welcome")({
  validateSearch: (raw: Record<string, unknown>) => ({
    ...(pages.some((p) => p === raw.page) ? { page: pages.find((p) => p === raw.page) } : {}),
    ...(typeof raw.album === "string" ? { album: raw.album } : {}),
  }),
  head: () => ({
    links: [{ rel: "stylesheet", href: publicStyles }],
    meta: [
      { title: "Your albums, in one place. · Tonaris" },
      { name: "description", content: description },
      { property: "og:type", content: "website" },
      { property: "og:title", content: "Tonaris: your albums, in one place." },
      { property: "og:description", content: description },
    ],
  }),
  component: Welcome,
});

function Welcome() {
  const { page, album } = Route.useSearch();
  return <LandingPage page={page ?? "home"} album={album} />;
}
