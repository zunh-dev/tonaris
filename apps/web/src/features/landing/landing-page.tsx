import { useSignedIn } from "@/features/account/session";
import { InstallBanner } from "@/features/shell/install-banner";
import {
  ArrowDown,
  ArrowRight,
  ArrowUpRight,
  Download,
  Folder,
  Link2,
  ListMusic,
  MousePointer2,
  Share2,
  Tags,
  Terminal,
} from "lucide-react";

import { servicesSentence } from "@tonaris/domain";
import { Wordmark } from "@tonaris/ui/components/logo";

import { albumById } from "./albums";
import { Demo } from "./demo";
import { Cover } from "./samples";

function Entry({ member }: { member: boolean }) {
  return (
    <a className="welcome-entry" href={member ? "/" : "/sign-in"}>
      {member ? "Open Tonaris" : "Sign in"} <ArrowUpRight size={15} aria-hidden />
    </a>
  );
}

function HowItWorks() {
  return (
    <section className="welcome-block" id="how-it-works">
      <h2>
        One album. <span>Many ways back to it.</span>
      </h2>
      <div className="welcome-steps">
        <a href="/help/add-albums/paste-links">
          <div className="step-art step-add" aria-hidden>
            <div>
              <Link2 />
              open.spotify.com/album/…
            </div>
            <div>
              <Cover album={albumById("field")} />
              <span>
                <b>Field Notes</b>Noor Halvorsen · 2021
              </span>
            </div>
          </div>
          <h3>
            Paste a link <ArrowRight />
          </h3>
          <p>
            Someone sends you an album. Paste the link and Tonaris fills in the cover, artist and
            year.
          </p>
        </a>
        <a href="/help/organize/one-album-many-lists">
          <div className="step-art step-lists" aria-hidden>
            <div>
              <Folder />
              Moods
            </div>
            <div>
              <ListMusic />
              Late night
            </div>
            <div>
              <Cover album={albumById("field")} />
              Field Notes
            </div>
          </div>
          <h3>
            File it in several lists <ArrowRight />
          </h3>
          <p>
            Keep Field Notes in Late night, Ambient and 2020s. Change its details once and every
            list stays up to date.
          </p>
        </a>
        <a href="/help/browse/listen">
          <div className="step-art step-listen" aria-hidden>
            <div>
              {albumById("field").services.map((name) => (
                <span key={name}>
                  {name}
                  <ArrowUpRight />
                </span>
              ))}
            </div>
          </div>
          <h3>
            Choose where to listen <ArrowRight />
          </h3>
          <p>
            Keep links to different services on the same album. Open it in the app you use today,
            even if a friend uses another.
          </p>
        </a>
      </div>
      <p className="welcome-services">Works with {servicesSentence("and")}.</p>
    </section>
  );
}

const features = [
  {
    icon: Tags,
    title: "Make it personal",
    copy: "Record who recommended an album, rate it or add a note about the night you heard it live.",
    path: "fields/custom-fields",
  },
  {
    icon: Share2,
    title: "Share a corner of your collection",
    copy: "Send a list to a friend or invite them to edit a folder together. Everything else stays private.",
    path: "share/ways-to-share",
  },
  {
    icon: Terminal,
    title: "Connect an AI assistant",
    copy: "Ask a connected assistant to sort new finds or build a list from your collection through MCP.",
    path: "agents/what-agents-do",
  },
  {
    icon: Download,
    title: "Take your data with you",
    copy: "Export your albums, lists and links to keep a copy outside Tonaris.",
    path: "account/export",
  },
];
function Features() {
  return (
    <section className="welcome-block" id="features">
      <div className="welcome-feature">
        <div>
          <h2>
            Find it by the cover.
            <br />
            <span>Or the year. Or the mood.</span>
          </h2>
          <p>
            Browse the grid when you remember the artwork. Switch to rows to scan dates, or slow
            down with one album at a time in Gatefold.
          </p>
          <a href="/help/browse/covers-or-rows">
            Explore the views <ArrowRight />
          </a>
        </div>
        <div className="feature-covers" aria-hidden>
          {(["uv", "bloom", "radio"] as const).map((id) => (
            <Cover key={id} album={albumById(id)} size="feature" />
          ))}
        </div>
      </div>
      <div className="feature-links">
        {features.map(({ icon: Icon, title, copy, path }) => (
          <a key={path} href={"/help/" + path}>
            <Icon aria-hidden />
            <h3>
              {title}
              <ArrowRight aria-hidden />
            </h3>
            <p>{copy}</p>
          </a>
        ))}
      </div>
    </section>
  );
}

export function LandingPage() {
  const member = useSignedIn();
  return (
    <div data-install-room="">
      <div className="welcome">
        <header>
          <div className="welcome-inner">
            <a href="/welcome" aria-label="Tonaris home">
              <Wordmark size="page" />
            </a>
            <nav aria-label="Main">
              <a href="#how-it-works">How it works</a>
              <a href="#features">Features</a>
              <a href="/help">Help</a>
            </nav>
            <Entry member={member} />
          </div>
        </header>
        <main className="welcome-inner">
          <div className="welcome-intro">
            <div>
              <h1>
                Your albums, <em>in one place.</em>
              </h1>
              <p>
                Collect albums across streaming services. Organize them into folders and lists, then
                open them wherever you listen.
              </p>
            </div>
            <a href="#collection">
              Try the collection <ArrowDown aria-hidden />
            </a>
          </div>
          <Demo />
          <p className="welcome-caption">
            <MousePointer2 size={15} aria-hidden />
            Choose a list, switch views or open an album in this sample collection.
          </p>
          <HowItWorks />
          <Features />
          <section className="welcome-join">
            <div>
              <h2>Tonaris is invite-only.</h2>
              <p>
                {member
                  ? "You’re signed in. Your collection is ready."
                  : "Already invited? Open the link in your email to join."}
              </p>
            </div>
            <Entry member={member} />
          </section>
        </main>
        <footer className="welcome-inner">
          <Wordmark />
          <p>
            Album details from MusicBrainz and the Cover Art Archive.
            <br />
            All sample albums are fictional.
          </p>
          <nav aria-label="Footer">
            <a href="#how-it-works" className="min-[701px]:hidden">
              How it works
            </a>
            <a href="#features" className="min-[701px]:hidden">
              Features
            </a>
            <a href="/help">Help</a>
            <a href="/terms">Terms</a>
            <a href="/privacy">Privacy</a>
          </nav>
        </footer>
      </div>
      <InstallBanner signedIn={member} />
    </div>
  );
}
