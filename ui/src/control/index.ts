import { MockControlClient } from "./mock";
import { TauriControlClient } from "./tauri";
import type { ControlClient } from "./types";

function isTauriRuntime(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

export const controlClient: ControlClient = isTauriRuntime()
  ? new TauriControlClient()
  : new MockControlClient();

export type * from "./types";
