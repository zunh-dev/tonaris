import { describe, expect, test } from "bun:test";

import { streamingServices } from "@tonaris/domain";
import destinations from "@tonaris/domain/fixtures/service-links.json";

import { appLink, serviceDestination } from "./app-links";
import { ordered } from "./service-choices";

describe("appLink (TS-43)", () => {
  test("a playlist of each service with an app (TON-325)", () => {
    expect(appLink("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M")).toBe(
      "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
    );
    expect(appLink("https://music.apple.com/us/playlist/pl.u-mJy81PGFAK4lKl")).toBe(
      "music://music.apple.com/us/playlist/pl.u-mJy81PGFAK4lKl",
    );
    expect(appLink("https://open.qobuz.com/playlist/1141084")).toBe("qobuzapp://playlist/1141084");
    expect(appLink("https://tidal.com/playlist/b90223df-7808-4c72-97e6-96915f350189")).toBe(
      "tidal://playlist/b90223df-7808-4c72-97e6-96915f350189",
    );
    expect(
      appLink("https://music.youtube.com/playlist?list=PLx0sYbCqOb8TBPRdmBHs5Iftvv9TPboYG"),
    ).toBeUndefined();
  });

  test("an Apple link without a storefront stays without one", () => {
    expect(appLink("https://music.apple.com/album/1440783617")).toBe(
      "music://music.apple.com/album/1440783617",
    );
  });

  test("anything unreadable has no app link", () => {
    expect(appLink("https://example.com/album/1")).toBeUndefined();
    expect(appLink("https://spotify.link/AbCdEf")).toBeUndefined();
  });
});

const service = (value: string) => {
  const known = streamingServices.find((item) => item === value);
  if (!known) throw new Error(value);
  return known;
};

test("the album sheet offers saved links in order and chooses the matching desktop app", () => {
  for (const { order, links, services } of destinations.albums) {
    const choices = ordered(
      links.map((link) => ({ url: link.url, appUrl: link.appUrl, service: service(link.service) })),
      order.map(service),
    );
    expect(choices.map((link) => link.service)).toEqual(services.map(service));
    for (const { url, appUrl } of choices) {
      const web = { href: url, target: "_blank", rel: "noopener noreferrer" };
      expect(serviceDestination(url, "web")).toEqual(web);
      expect(serviceDestination(url, "app")).toEqual(appUrl === null ? web : { href: appUrl });
    }
  }
});
