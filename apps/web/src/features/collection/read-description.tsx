// Viewers browse a share without the workspace inspector (DS-70, DS-72).
import { useState } from "react";

import type { Album } from "@tonaris/domain";
import { Button } from "@tonaris/ui/components/button";
import { Dialog, DialogContent, DialogTitle } from "@tonaris/ui/components/dialog";

import { DescriptionMarkdown } from "./description-text";

export function ReadDescription({ album }: { album: Album }) {
  const [open, setOpen] = useState(false);
  if (!album.description) return null;
  return (
    <>
      <Button
        variant="ghost"
        size="sm"
        className="shrink-0 self-center text-small max-md:min-h-11"
        aria-label={`Read description of ${album.title}`}
        aria-haspopup="dialog"
        aria-expanded={open}
        onKeyDown={(event) => {
          if (open) event.stopPropagation();
        }}
        onClick={() => setOpen(true)}
      >
        Description
      </Button>
      {open && (
        <Dialog open onOpenChange={setOpen}>
          <DialogContent>
            <DialogTitle className="pr-8 break-words">{album.title}</DialogTitle>
            <DescriptionMarkdown text={album.description} />
          </DialogContent>
        </Dialog>
      )}
    </>
  );
}
