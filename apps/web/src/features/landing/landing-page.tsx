import { useSignedIn } from "@/features/account/session";
import { InstallBanner } from "@/features/shell/install-banner";
import { ArrowRight, ArrowUpRight, ChevronRight, Menu, X } from "lucide-react";
import { useState } from "react";

import { Logo } from "@tonaris/ui/components/logo";

import { albums, albumById } from "./albums";
import { Demo, AlbumRail, HeroCover } from "./demo";
import { Sky, SamplePage, samples } from "./samples";
import { Features, Tour } from "./tour";

export const landingTitleId = "landing-title";
export const pages = ["home", "tour", "features", "demo"] as const;
export type LandingSection = (typeof pages)[number];

export function Word() {
  return (
    <a className="word" href="/welcome" aria-label="Tonaris home">
      <Logo className="chorus" />
      Tonaris
    </a>
  );
}

function Entry({ member }: { member: boolean }) {
  return (
    <a className="secondary enter" href={member ? "/" : "/sign-in"}>
      {member ? "Open Tonaris" : "Sign in"}
      <ArrowUpRight className="ico" aria-hidden />
    </a>
  );
}

function Mast({ page, member }: { page: LandingSection; member: boolean }) {
  const [open, setOpen] = useState(false);
  const links = (
    <>
      <a
        className="navlink"
        aria-current={page === "tour" ? "page" : undefined}
        href="/welcome?page=tour"
      >
        How it works
      </a>
      <a
        className="navlink"
        aria-current={page === "features" ? "page" : undefined}
        href="/welcome?page=features"
      >
        Features
      </a>
      <a className="navlink" href="/help">
        Help
      </a>
    </>
  );
  return (
    <header className="mast">
      <Word />
      <nav aria-label="Main">{links}</nav>
      <div className="row">
        <Entry member={member} />
        <button
          type="button"
          className="hamburger"
          aria-label="Menu"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          {open ? <X aria-hidden /> : <Menu aria-hidden />}
        </button>
      </div>
      {open && (
        <div className="floatMenu">
          {links}
          <a href="/welcome?page=demo" className="navlink">
            Explore demo <ArrowRight className="ico" aria-hidden />
          </a>
        </div>
      )}
    </header>
  );
}

function Footer() {
  return (
    <footer className="footer">
      <Word />
      <p>
        Album details from MusicBrainz and the Cover Art Archive.
        <br />
        All sample albums are fictional.
      </p>
      <div className="row right">
        <a href="/help">Help</a>
        <a href="/terms">Terms</a>
        <a href="/privacy">Privacy</a>
      </div>
    </footer>
  );
}

export function LandingPage({
  page = "home",
  album,
}: {
  page?: LandingSection;
  album?: string | undefined;
}) {
  const member = useSignedIn();
  const [chosen, setChosen] = useState(
    () => albums.find((a) => a.id === album) ?? albumById("bluehour"),
  );
  const [feature, setFeature] = useState(0);
  const mast = <Mast member={member} page={page} />;
  const demo = "/welcome?page=demo&album=" + chosen.id;
  const art =
    page === "tour"
      ? 8
      : page === "features"
        ? ([0, 4, 1, 0, 9, 7][feature] ?? 0)
        : page === "demo"
          ? 0
          : samples.indexOf(chosen);
  return (
    <div data-install-room="">
      <SamplePage art={art}>
        {page === "demo" ? (
          <Demo initial={chosen} brand={<Word />} />
        ) : (
          <>
            {page === "home" ? (
              <>
                <div className="hero">
                  <Sky album={chosen} />
                  {mast}
                  <main className="spread" aria-labelledby={landingTitleId}>
                    <section className="intro">
                      <h1 id={landingTitleId}>
                        Your albums, <br />
                        <em>in one place.</em>
                      </h1>
                      <p>
                        Collect albums across streaming services. Organize them in lists, add notes
                        and open them where you listen.
                      </p>
                      <div className="actions">
                        <a href={demo} className="primary">
                          Explore demo <ArrowRight className="ico" aria-hidden />
                        </a>
                        <span className="desktopOnly quiet free">No sign-in needed</span>
                        <a href="/welcome?page=tour" className="smallOnly inline">
                          How it works <ChevronRight className="ico" aria-hidden />
                        </a>
                      </div>
                    </section>
                    <div className="public-focus">
                      <HeroCover chosen={chosen} items={samples} select={setChosen} href={demo} />
                      <div className="caption" aria-live="polite">
                        <strong>{chosen.title}</strong>
                        <span>
                          {chosen.artist} · {chosen.year}
                        </span>
                      </div>
                    </div>
                  </main>
                  <section className="rail" aria-label="Late night sample list">
                    <a className="railLabel" href={demo}>
                      <span className="kicker">Sample list</span>
                      <strong>
                        Late night <ArrowUpRight className="ico" aria-hidden />
                      </strong>
                    </a>
                    <AlbumRail chosen={chosen} select={setChosen} items={samples} />
                  </section>
                </div>
                <section className="partners" aria-label="Supported services">
                  <p className="kicker">Save links from</p>
                  <div className="names">
                    <span>Spotify</span>
                    <i />
                    <span>Apple Music</span>
                    <i />
                    <span>Qobuz</span>
                    <i />
                    <span>Tidal</span>
                    <i />
                    <span>YouTube Music</span>
                  </div>
                </section>
                <section className="invite" aria-label="Invitations">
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
              </>
            ) : (
              <>
                {mast}
                {page === "features" ? (
                  <Features feature={feature} setFeature={setFeature} />
                ) : (
                  <Tour />
                )}
              </>
            )}
            <Footer />
          </>
        )}
      </SamplePage>
      <InstallBanner signedIn={member} />
    </div>
  );
}
