// The catch-up notice (DS-81, TON-337). A workspace opened again, or reconnected after a while away, receives the
// changes saved elsewhere meanwhile and applies them together once they are all in; with thousands, the page is busy
// for a moment. Meanwhile a notice covers the workspace and takes no taps or clicks, saying why. It fades in only
// after 400 ms (`.catch-up-delayed`), so a short catch-up never flashes it; an opacity animation and the spinner's
// rotation run off the main thread, so both keep going while the page applies the changes.

import { LoaderCircle } from "lucide-react";

import { useCatchingUp } from "./sync-provider";

const number = new Intl.NumberFormat("en");

export function CatchUpNotice() {
  const catchingUp = useCatchingUp();
  if (catchingUp === undefined) return null;
  return (
    <div
      data-slot="catch-up-notice"
      // On the command palette's layer, above any dialog left open (DS-18).
      className="catch-up-delayed fixed inset-0 z-70 grid place-items-center bg-scrim p-4"
    >
      <div className="flex w-full max-w-sm items-start gap-3 rounded-xl bg-raised p-5 text-fg-primary shadow-floating">
        <LoaderCircle
          strokeWidth={1.5}
          aria-hidden
          className="mt-0.5 size-5 shrink-0 text-fg-secondary motion-safe:animate-spin"
        />
        <div className="flex min-w-0 flex-col gap-1.5">
          <output className="text-title">Catching up…</output>
          <p className="text-base text-fg-secondary">
            Bringing in {number.format(catchingUp)} {catchingUp === 1 ? "change" : "changes"} made
            elsewhere since this device was last up to date.
          </p>
        </div>
      </div>
    </div>
  );
}
