import type { HelpSlug } from "@/help/pages.gen";
import { Link } from "@tanstack/react-router";
import { ArrowUpRight, Search } from "lucide-react";
import { useId } from "react";

import { cn } from "@tonaris/ui/lib/utils";

import { panorama } from "../landing/artwork";
import { HelpFrame, useOpenHelpSearch } from "./help-frame";
import { Keys } from "./keys";
import { helpPage, sectionsWithPages, sectionText } from "./pages";
import { sectionIcons } from "./section-icons";

const guides = [
  {
    slug: "start-here/what-tonaris-is",
    line: "A quick introduction to albums, lists and folders.",
    image: "tide",
  },
  {
    slug: "start-here/your-first-ten-minutes",
    line: "Save your first album and open it where you listen.",
    image: "suns",
  },
  {
    slug: "share/ways-to-share",
    line: "Send a list to a friend or build a collection together.",
    image: "bloom",
  },
] as const satisfies readonly { slug: HelpSlug; line: string; image: string }[];

function HomeSearch() {
  const openSearch = useOpenHelpSearch();
  const id = useId();
  return (
    <search className="w-full max-w-2xl">
      <form action="/help/search" method="get" className="relative">
        <label htmlFor={id} className="sr-only">
          Search Help
        </label>
        <Search
          aria-hidden
          strokeWidth={1.5}
          className="pointer-events-none absolute top-1/2 left-4 size-5 -translate-y-1/2 text-fg-tertiary"
        />
        <input
          id={id}
          name="q"
          type="search"
          autoComplete="off"
          enterKeyHint="search"
          placeholder="Search Help, such as “share a list”"
          value=""
          onChange={(event) => openSearch(event.target.value)}
          className="h-12 w-full rounded-lg border border-subtle bg-panel pr-4 pl-12 text-[1rem] text-fg-primary focus-ring transition-colors duration-100 outline-none placeholder:text-fg-tertiary hover:border-strong md:pr-20"
        />
        <span
          aria-hidden
          className="pointer-events-none absolute top-1/2 right-4 -translate-y-1/2 max-md:hidden"
        >
          <Keys k="⌘ K" />
        </span>
      </form>
    </search>
  );
}

export function HelpHome() {
  return (
    <HelpFrame>
      <div className="flex flex-col gap-12">
        <section className="flex flex-col gap-3">
          <h1 className="text-[clamp(2rem,4vw,3rem)] leading-tight font-semibold tracking-[-0.05em] text-fg-primary">
            Tonaris Help
          </h1>
          <p className="mb-3 text-lead text-fg-secondary">
            Learn how to save, organize and share the albums you love.
          </p>
          <HomeSearch />
        </section>
        <section aria-labelledby="new-here">
          <h2
            className="mb-5 text-[1.25rem] font-semibold tracking-tight text-fg-primary"
            id="new-here"
          >
            New here?
          </h2>
          <ul className="grid gap-4 sm:grid-cols-3 md:max-lg:grid-cols-1">
            {guides.map(({ slug, line, image }) => {
              const page = helpPage(slug);
              if (!page) return null;
              return (
                <li key={slug}>
                  <Link
                    to="/help/$"
                    params={{ _splat: slug }}
                    className="group flex h-full flex-col overflow-hidden rounded-xl border border-subtle bg-panel focus-ring transition-colors hover:border-strong max-sm:flex-row md:max-lg:flex-row"
                  >
                    <div className="relative h-32 shrink-0 overflow-hidden max-sm:h-auto max-sm:w-[30%] md:max-lg:h-auto md:max-lg:w-[28%]">
                      <img
                        alt=""
                        src={panorama(image)}
                        className="absolute inset-0 size-full object-cover motion-safe:transition-transform motion-safe:duration-300 motion-safe:group-hover:scale-105"
                      />
                    </div>
                    <div className="flex flex-1 flex-col gap-1.5 p-5 max-sm:p-4">
                      <h3 className="flex items-start justify-between gap-2 leading-snug font-semibold tracking-tight text-fg-primary">
                        {page.title}
                        <ArrowUpRight
                          aria-hidden
                          className="mt-0.5 size-4 shrink-0 text-fg-tertiary group-hover:text-fg-primary"
                        />
                      </h3>
                      <p className="text-[0.875rem] leading-relaxed text-fg-secondary">{line}</p>
                    </div>
                  </Link>
                </li>
              );
            })}
          </ul>
        </section>
        <section aria-labelledby="topics">
          <h2
            className="mb-5 text-[1.25rem] font-semibold tracking-tight text-fg-primary"
            id="topics"
          >
            Browse by topic
          </h2>
          <ul className="grid gap-x-8 gap-y-9 sm:grid-cols-2 md:max-lg:grid-cols-1 xl:grid-cols-3">
            {sectionsWithPages().map(({ section, pages }) => {
              const Icon = sectionIcons[section.icon];
              return (
                <li key={section.id} className="border-t border-subtle pt-5">
                  <h3 className="mb-3 flex items-center gap-2.5 font-semibold tracking-tight text-fg-primary">
                    <Icon
                      aria-hidden
                      strokeWidth={1.6}
                      className={cn("size-[18px]", sectionText[section.color])}
                    />
                    {section.title}
                  </h3>
                  <ul className="flex flex-col gap-2 text-[0.875rem] leading-relaxed">
                    {pages.map((page) => (
                      <li key={page.slug}>
                        <Link
                          to="/help/$"
                          params={{ _splat: page.slug }}
                          className="rounded-sm text-fg-secondary underline-offset-4 focus-ring hover:text-fg-primary hover:underline"
                        >
                          {page.title}
                        </Link>
                      </li>
                    ))}
                  </ul>
                </li>
              );
            })}
          </ul>
        </section>
      </div>
    </HelpFrame>
  );
}
