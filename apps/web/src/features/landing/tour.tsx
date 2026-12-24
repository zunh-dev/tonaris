import {
  ArrowLeft,
  ArrowRight,
  Check,
  ChevronDown,
  ChevronRight,
  Download,
  FileText,
  Folder,
  Link2,
  ListMusic,
  Search,
  Share2,
  Smartphone,
  Sparkles,
} from "lucide-react";
import { useState } from "react";

import { Logo } from "@tonaris/ui/components/logo";

import { albumById, type LandingAlbum } from "./albums";
import { Cover, SampleLinks, Sky, samples, shelves } from "./samples";
const tourSteps = [
  [
    "Paste a link",
    "Copy an album link from your streaming app. Tonaris looks up the title, artist, year and artwork. You can change any of them.",
  ],
  [
    "Choose lists",
    "Try putting Field Notes in more than one list. Edit the album once and the change appears in every list.",
  ],
  [
    "Add a note",
    "Remember who recommended the album or when you first heard it. Add your own fields for dates, ratings or tags.",
  ],
  [
    "Open the album",
    "Keep links to several services on one album. Choose where to open it each time you listen.",
  ],
] as const;
const featureData = [
  [
    Folder,
    "Folders & lists",
    "File it twice. Edit it once.",
    "Group lists in folders by genre, mood or year. Put one album in several lists and keep its notes and links together.",
    "Browse the demo",
    "/welcome?page=demo&album=field",
  ],
  [
    Search,
    "Search",
    "Find it by a detail.",
    "Search by album, artist or list. Press ⌘K on Mac or Ctrl K on Windows to search your collection and run commands.",
    "How search works",
    "/help/browse/search-and-commands",
  ],
  [
    Share2,
    "Sharing",
    "Share one part of your collection.",
    "Invite someone to view or edit a folder or list. Send a view-only link to anyone. The rest of your collection stays private.",
    "How sharing works",
    "/help/share/ways-to-share",
  ],
  [
    Smartphone,
    "On your phone",
    "Pick an album on the way out.",
    "Browse lists, search your collection and open albums in your streaming app. Add Tonaris to your Home Screen. Use a computer for full editing.",
    "Using Tonaris on a phone",
    "/help/phone/on-your-phone",
  ],
  [
    Sparkles,
    "AI agents",
    "Give an agent a job.",
    "Connect ChatGPT, Claude or Codex via MCP. Choose whether an agent can read or manage your collection. You approve requests to move albums to Trash.",
    "About agent permissions",
    "/help/agents/what-agents-do",
  ],
  [
    Download,
    "Export",
    "Take your collection with you.",
    "Download your album details, links, lists and notes in a ZIP file. Read the Markdown files or use the JSON data in another tool.",
    "About your data",
    "/help/account/export",
  ],
] as const;

const field = albumById("field");
function Detail({ album = field }: { album?: LandingAlbum }) {
  return (
    <div className="row item">
      <Cover album={album} />
      <div>
        <h3>{album.title}</h3>
        <p className="muted">
          {album.artist} · {album.year}
        </p>
      </div>
    </div>
  );
}
export function Tour() {
  const [step, advance] = useState(0);
  const [filed, save] = useState([0, 3]);
  const [note, write] = useState(
    "Mira sent this on the train home. Start with this one next time it rains.",
  );
  const next = tourSteps[step + 1];
  return (
    <main className="chapter">
      <div className="topcopy">
        <div className="kicker">How it works</div>
        <h1>From link to collection.</h1>
      </div>
      <div className="duo">
        <div className="steps">
          {tourSteps.map(([title, copy], i) => (
            <button
              type="button"
              className="step"
              key={title}
              aria-expanded={step === i}
              onClick={() => advance(i)}
            >
              <span className="ordinal">0{i + 1}</span>
              <span className="words">
                <strong>{title}</strong>
                {step === i && <span className="text">{copy}</span>}
              </span>
              {step === i ? (
                <ChevronDown className="ico" aria-hidden />
              ) : (
                <ChevronRight className="ico" aria-hidden />
              )}
            </button>
          ))}
        </div>
        <p className="smallOnly text">{tourSteps[step]?.[1]}</p>
        <div className="scene">
          <Sky album={field} />
          <div className="cardUI">
            <div className="row space sceneTitle">
              <h2>{["Add album", "Add to lists", "Custom fields", "Open in"][step]}</h2>
            </div>
            <div className="stack">
              {step === 0 && (
                <>
                  <div className="fieldlabel">Album link</div>
                  <div className="bar">
                    <Link2 className="ico" aria-hidden />
                    <span>open.spotify.com/album/…</span>
                    <Check className="ico" aria-hidden />
                  </div>
                </>
              )}
              <Detail />
              {step === 0 ? (
                <div className="row quiet found">
                  <Check className="ico" aria-hidden /> Album details found
                </div>
              ) : (
                <div className="paperLine" />
              )}
              {step === 1 &&
                ([0, 3, 2] as const).map((i) => (
                  <button
                    type="button"
                    key={i}
                    className="checkrow"
                    aria-pressed={filed.includes(i)}
                    onClick={() =>
                      save(filed.includes(i) ? filed.filter((x) => x !== i) : [...filed, i])
                    }
                  >
                    <span className="row">
                      <ListMusic className="ico" aria-hidden />
                      {shelves[i].name}
                    </span>
                    <span className={filed.includes(i) ? "box checked" : "box"}>
                      {filed.includes(i) && <Check className="ico" aria-hidden />}
                    </span>
                  </button>
                ))}
              {step === 2 && (
                <>
                  <label className="fieldlabel" htmlFor="sample-note">
                    Listening notes
                  </label>
                  <textarea
                    className="bar note"
                    rows={3}
                    id="sample-note"
                    value={note}
                    onChange={(event) => write(event.target.value)}
                  />
                  <div className="row space">
                    <span className="quiet">First listen</span>
                    <strong>18 Oct 2021</strong>
                  </div>
                </>
              )}
              {step === 3 && <SampleLinks album={field} />}
            </div>
          </div>
        </div>
      </div>
      <div className="row space nextpage">
        <a href="/welcome" className="quiet inline">
          <ArrowLeft className="ico" aria-hidden />
          Overview
        </a>
        {next ? (
          <button type="button" className="primary" onClick={() => advance(step + 1)}>
            {next[0]} <ArrowRight className="ico" aria-hidden />
          </button>
        ) : (
          <a className="primary" href="/welcome?page=demo&album=field">
            See Field Notes in the demo <ArrowRight className="ico" aria-hidden />
          </a>
        )}
      </div>
    </main>
  );
}

const row = (name: string, count?: number) => (
  <div className={"row folder " + (count ? "depth1" : "depth0")}>
    {count ? <ListMusic className="ico" aria-hidden /> : <Folder className="ico" aria-hidden />}
    {name}
    <span className="muted">{count}</span>
  </div>
);

function Example({ id }: { id: number }) {
  switch (id) {
    case 0:
      return (
        <div className="cardUI">
          <h2>Collection</h2>
          {row("Moods")}
          {row("Late night", 10)}
          {row("Slow mornings", 4)}
          {row("Years")}
          {row("2021", 1)}
          <div className="paperLine" />
          <Detail />
          <div className="row wrap">
            <span className="tag">Late night</span>
            <span className="tag">2021</span>
          </div>
        </div>
      );
    case 1:
      return (
        <div className="cardUI stack">
          <div className="bar">
            <Search className="ico" aria-hidden />
            Night
          </div>
          <div className="kicker">Lists</div>
          {row("Late night", 10)}
          <div className="paperLine" />
          <div className="kicker">Albums</div>
          <Detail album={albumById("bus")} />
        </div>
      );
    case 2:
      return (
        <div className="cardUI stack">
          <div className="row space">
            <h2>Share Late night</h2>
            <Share2 className="ico" aria-hidden />
          </div>
          <div className="paperLine" />
          <div className="row">
            <span className="avatar">M</span>
            <div>
              Mira
              <br />
              <span className="muted">Can edit</span>
            </div>
          </div>
          <div className="paperLine" />
          <div className="row">
            <Link2 className="ico" aria-hidden />
            Anyone with the link
          </div>
          <div className="bar space">
            View only <Check className="ico" aria-hidden />
          </div>
        </div>
      );
    case 3:
      return (
        <div className="device">
          <div className="row space phoneTitle">
            <Logo className="chorus" />
            9:41
          </div>
          <h2>Late night</h2>
          <p className="muted">10 albums</p>
          {samples.slice(0, 4).map((a) => (
            <Detail key={a.id} album={a} />
          ))}
          <div className="phoneLine" />
        </div>
      );
    case 4:
      return (
        <div className="convo">
          <p>Which albums are in both Late night and Slow mornings?</p>
          <div className="cardUI stack">
            <div className="row">
              <Sparkles className="ico" aria-hidden />I found four albums.
            </div>
            {shelves[1].items.map((a) => (
              <div key={a.id} className="row">
                <Cover album={a} />
                {a.title}
              </div>
            ))}
          </div>
        </div>
      );
    default:
      return (
        <div className="cardUI stack">
          <div className="row">
            <Download className="ico" aria-hidden />
            <h2>Tonaris export.zip</h2>
          </div>
          <div className="paperLine" />
          {row("Albums")}
          <div className="row folder depth1">
            <FileText className="ico" aria-hidden />
            Field Notes.md
          </div>
          <div className="row folder depth1">
            <FileText className="ico" aria-hidden />
            Quiet Machines.md
          </div>
          {row("Lists")}
          <div className="row folder depth0">
            <FileText className="ico" aria-hidden />
            Collection data · JSON
          </div>
        </div>
      );
  }
}

export function Features({
  feature,
  setFeature,
}: {
  feature: number;
  setFeature: (n: number) => void;
}) {
  const [, , title, copy, more, href] = featureData[feature] ?? featureData[0];
  const next = (feature + 1) % featureData.length;
  const art = samples[[0, 4, 1, 0, 9, 7][feature] ?? 0] ?? field;
  return (
    <main className="chapter features">
      <fieldset className="featureTabs" aria-label="Features">
        {featureData.map(([Icon, name], i) => (
          <button
            type="button"
            key={name}
            className="choice"
            aria-pressed={feature === i}
            onClick={() => setFeature(i)}
          >
            <Icon className="ico" aria-hidden />
            {name}
          </button>
        ))}
      </fieldset>
      <div className="duo">
        <div className="scene">
          <Sky album={art} />
          <Example id={feature} />
        </div>
        <section className="featCopy">
          <h1>{title}</h1>
          <p className="text">{copy}</p>
          <a className="inline" href={href}>
            {more}
            <ArrowRight className="ico" aria-hidden />
          </a>
        </section>
      </div>
      <div className="row space nextpage">
        <a className="quiet inline" href="/welcome?page=tour">
          <ArrowLeft className="ico" aria-hidden />
          How it works
        </a>
        <button type="button" className="secondary" onClick={() => setFeature(next)}>
          {featureData[next]?.[1]}
          <ArrowRight className="ico" aria-hidden />
        </button>
      </div>
    </main>
  );
}
