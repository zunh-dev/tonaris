// Write descriptions for albums, streaming links, and list memberships (DRIFT-133).

import { shownLink } from "@/features/capture/outcomes";

import { serviceNames, type Mutation } from "@tonaris/domain";

import { capitalized, quoted, type Described, type Names } from "./describe-kit";

export type AlbumMutation = Extract<
  Mutation,
  { name: `album.${string}` | `link.${string}` | `membership.${string}` }
>;

export function isAlbumMutation(mutation: Mutation): mutation is AlbumMutation {
  return (
    mutation.name.startsWith("album.") ||
    mutation.name.startsWith("link.") ||
    mutation.name.startsWith("membership.")
  );
}

export function describeAlbumMutation(mutation: AlbumMutation, names: Names): Described {
  switch (mutation.name) {
    case "album.create": {
      const title = quoted(mutation.args.title, "an album");
      return { summary: `Add ${title}`, what: title, subject: capitalized(title) };
    }
    case "album.capture": {
      // Until saved, a capture is told apart by its link (DS-48).
      const title = quoted(
        names.album(mutation.args.albumId),
        `an album from ${shownLink(mutation.args.link)}`,
      );
      return { summary: `Add ${title}`, what: title, subject: capitalized(title) };
    }
    case "album.import": {
      const title = quoted(mutation.args.details.title, "an album");
      return { summary: `Add ${title}`, what: title, subject: capitalized(title) };
    }
    case "album.update": {
      const title = quoted(mutation.base.title ?? names.album(mutation.args.id), "an album");
      return { summary: `Edit ${title}`, what: `changes to ${title}`, subject: capitalized(title) };
    }
    case "album.describe": {
      const title = quoted(names.album(mutation.args.id), "an album");
      return {
        summary:
          mutation.args.description === null
            ? `Clear the description of ${title}`
            : `Describe ${title}`,
        what: `the description of ${title}`,
        subject: capitalized(`the description of ${title}`),
      };
    }
    case "album.setArtwork": {
      const title = quoted(names.album(mutation.args.id), "an album");
      return {
        summary: `Change the artwork of ${title}`,
        what: `the artwork of ${title}`,
        subject: capitalized(`the artwork of ${title}`),
      };
    }
    case "album.delete": {
      const title = quoted(names.album(mutation.args.id), "an album");
      return {
        summary: `Delete ${title} from the collection`,
        what: `the deletion of ${title}`,
        subject: capitalized(title),
      };
    }
    case "link.set": {
      const title = quoted(names.album(mutation.args.albumId), "an album");
      const link = `the ${serviceNames[mutation.args.service]} link`;
      const subject = capitalized(`${link} of ${title}`);
      return mutation.base.url === null
        ? { summary: `Add ${link} to ${title}`, what: `${link} for ${title}`, subject }
        : { summary: `Replace ${link} of ${title}`, what: `the new ${link} for ${title}`, subject };
    }
    case "link.remove": {
      const title = quoted(names.album(mutation.args.albumId), "an album");
      const link = `the ${serviceNames[mutation.args.service]} link`;
      const subject = capitalized(`${link} of ${title}`);
      return {
        summary: `Remove ${link} from ${title}`,
        what: `the removal of ${link} from ${title}`,
        subject,
      };
    }
    case "membership.add": {
      const album = quoted(names.album(mutation.args.albumId), "an album");
      const list = quoted(names.container(mutation.args.listId)?.name, "a list");
      return {
        summary: `Add ${album} to ${list}`,
        what: `${album} in ${list}`,
        subject: capitalized(`${album} in ${list}`),
      };
    }
    case "membership.remove": {
      const album = quoted(names.album(mutation.args.albumId), "an album");
      const list = quoted(names.container(mutation.args.listId)?.name, "a list");
      return {
        summary: `Remove ${album} from ${list}`,
        what: `the removal of ${album} from ${list}`,
        subject: capitalized(`${album} in ${list}`),
      };
    }
    default:
      return mutation satisfies never;
  }
}
