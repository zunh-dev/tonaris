// The write tools for ordinary operations (TS-63, FR-10.4), recovery from Trash among them (FR-10.7), offered to
// Manage collection connections only (TS-62). Split by domain (DRIFT-133) over one shared runner and CAS kit.

import type { McpServer } from "@modelcontextprotocol/server";

import { registerAlbumWriteTools } from "./write-albums";
import { registerContainerWriteTools } from "./write-containers";
import { registerFieldWriteTools } from "./write-fields";
import { createWriteEnv, type WriteToolsContext } from "./write-kit";
import { registerTrashAndShareWriteTools, shareTokenOf } from "./write-trash-shares";

export { shareTokenOf, type WriteToolsContext };

export function registerWriteTools(server: McpServer, context: WriteToolsContext): void {
  const env = createWriteEnv(server, context);
  registerContainerWriteTools(env);
  registerAlbumWriteTools(env);
  registerFieldWriteTools(env);
  registerTrashAndShareWriteTools(env);
}
