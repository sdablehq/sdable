import { windowGeometry } from "./window-geometry";
import { emit } from "@tauri-apps/api/event";
import type { InvokeArgs } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";

type Invoke = (command: string, args?: InvokeArgs) => unknown;
type Respond = (command: string, args: Record<string, any>, fallback: Invoke, invoke: Invoke) => unknown;
type Target = Window & { __TAURI_INTERNALS__?: { invoke: Invoke } };

export interface ScenarioPageIpc {
  respond(layer: "base" | "scenario", handler: Respond): void;
  emit: typeof emit;
}

declare global {
  interface Window {
    scenarioPageIpc: ScenarioPageIpc;
  }
}

function install(target: Target): ScenarioPageIpc {
  let internals: Target["__TAURI_INTERNALS__"];
  const handlers: Partial<Record<"base" | "scenario", Respond>> = {};
  Object.defineProperty(target, "__TAURI_INTERNALS__", {
    configurable: true,
    get: () => internals,
    set(next: Target["__TAURI_INTERNALS__"]) {
      if (next === internals) return;
      internals = next;
      if (!next) return;
      const original = next.invoke;
      const native: Invoke = (command, args) => command.startsWith("plugin:window|")
        ? windowGeometry(command, args)
        : original(command, args);
      const base: Invoke = (command, args) => handlers.base
        ? handlers.base(command, args as Record<string, any> ?? {}, native, invoke)
        : native(command, args);
      const invoke: Invoke = (command, args) => handlers.scenario
        ? handlers.scenario(command, args as Record<string, any> ?? {}, base, invoke)
        : base(command, args);
      mockIPC(invoke, { shouldMockEvents: true });
    },
  });
  return { respond: (layer, handler) => { handlers[layer] = handler; }, emit };
}

window.scenarioPageIpc ??= install(window);
