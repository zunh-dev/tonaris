// Share the web mark and current agreement. No remote content is loaded at startup.
import { renderToStaticMarkup } from "react-dom/server";

import { termsVersion } from "@tonaris/domain";

import { Logo } from "../../../packages/ui/src/components/logo";
import { TermsText } from "../src/features/legal/texts";

const root = new URL("../../../native/crates/tonaris-desktop/assets/", import.meta.url);
const logo = renderToStaticMarkup(<Logo />).replace(
  "<svg ",
  '<svg xmlns="http://www.w3.org/2000/svg" ',
);
const terms = renderToStaticMarkup(<TermsText support={undefined} />)
  .replaceAll(/<\/(?:p|h2)>/g, "\n\n")
  .replaceAll(/<[^>]+>/g, "")
  .replaceAll("&#x27;", "'")
  .replaceAll("&amp;", "&")
  .trim();
await Promise.all(
  Object.entries({
    "chorus.svg": logo + "\n",
    "terms.txt": termsVersion + "\n" + terms + "\n",
  }).map(async ([file, body]) => {
    const path = new URL(file, root);
    if (process.argv.includes("--check")) {
      if ((await Bun.file(path).text()) !== body)
        throw new Error("Run bun apps/web/scripts/desktop-welcome.tsx to refresh " + file);
    } else await Bun.write(path, body);
  }),
);
