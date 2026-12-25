// The sign-in pages' frame (DS-90): the wordmark, mark and name (TON-114), above one card, with the terms and privacy
// notice linked below it (TON-131). Each step names the page with its own heading, `signInTitleId`. On the pages a
// signed-out visitor reaches, the wordmark leads to the landing page (`home`, TON-155), which says what Tonaris is.

import { FooterLinks } from "@/features/legal/legal-page";
import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";

import { Wordmark } from "@tonaris/ui/components/logo";

import { albumById } from "../landing/albums";
import { Cover, Sky, SamplePage } from "../landing/samples";

export const signInTitleId = "sign-in-title";

export function SignInCard({ children, home = false }: { children: ReactNode; home?: boolean }) {
  if (home) {
    const album = albumById("bluehour");
    return (
      <SamplePage>
        <div className="sign">
          <header className="mast">
            <Link to="/welcome" aria-label="Tonaris, what it is" className="word">
              <Wordmark size="page" />
            </Link>
            <Link to="/help" className="inline">
              Help
            </Link>
          </header>
          <main className="signBody" aria-labelledby={signInTitleId}>
            <section className="signForm auth-controls">{children}</section>
            <div className="signPicture">
              <Sky album={album} />
              <Cover album={album} size="sign-in" />
            </div>
          </main>
          <footer className="footer">
            <p className="row">
              <Link to="/terms">Terms</Link>
              <Link to="/privacy">Privacy</Link>
            </p>
          </footer>
        </div>
      </SamplePage>
    );
  }
  return (
    <main
      aria-labelledby={signInTitleId}
      className="flex min-h-dvh flex-col items-center justify-center gap-6 p-6"
    >
      <p>
        <Wordmark size="page" />
      </p>
      <div className="flex w-full max-w-sm flex-col gap-4 rounded-xl border border-subtle bg-panel p-6">
        {children}
      </div>
      <FooterLinks />
    </main>
  );
}
