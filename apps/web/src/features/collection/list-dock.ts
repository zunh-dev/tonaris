import { createContext, useContext, useMemo, useState } from "react";

import { useMode } from "./collection-mode";
import { useViewContainerId } from "./collection-ui";
import { listOrder } from "./container-covers";
import { useCollectionData } from "./data";

/** The wide list and its inspector share one order and one pending jump. */
export function useListWorkspace(wide: boolean) {
  const { editing } = useMode();
  const id = useViewContainerId();
  const data = useCollectionData();
  const container = wide && editing && id ? data.tree.byId.get(id) : undefined;
  const list = container?.kind === "list" ? container : undefined;
  const albums = useMemo(() => (list ? listOrder(list.id, data) : []), [list, data]);
  const [target, setTarget] = useState<{ listId: string; albumId: string; focus: boolean }>();
  const [crop, setCrop] = useState<{ listId: string; position: number }>();
  return useMemo(
    () =>
      list && {
        list,
        albums,
        target: target?.listId === list.id ? target.albumId : undefined,
        focusTarget: target?.focus,
        jump: (albumId?: string, focus = false) =>
          setTarget(albumId ? { listId: list.id, albumId, focus } : undefined),
        position: crop?.listId === list.id ? crop.position : undefined,
        preview: (position?: number) =>
          setCrop(position === undefined ? undefined : { listId: list.id, position }),
      },
    [albums, list, target, crop],
  );
}

export type ListWorkspace = NonNullable<ReturnType<typeof useListWorkspace>>;
export const ListDock = createContext<ListWorkspace | undefined>(undefined);
export const useListDock = () => useContext(ListDock);
