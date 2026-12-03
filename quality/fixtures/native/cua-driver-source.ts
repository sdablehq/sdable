import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { knownTauriObservation, TAURI_OBSERVATION, upsertObservation } from "@sdable/service-runtime/observation";
import type { TauriObservation } from "@sdable/service-runtime/observation";
import { hasErrorCode } from "@sdable/node-operations/error-diagnostics";
import { previewObservationSource, previewObservationSources } from "../../../previews/tauri/src/observation-source.ts";
import { isRecord } from "../../contracts/value.ts";

export interface DriverFixtureFlags {
  fail?: boolean;
  killTarget?: boolean;
  effect?: string;
}

export interface CuaFixtureSources {
  observations(): TauriObservation[];
  flags(): DriverFixtureFlags;
  recordEvent(event: unknown): void;
}

export function cuaFixtureSources(runtimeRoot: string) {
  const flagsPath = join(runtimeRoot, "driver-test.json");
  const eventsPath = join(runtimeRoot, "sdk-events.jsonl");
  const sources: CuaFixtureSources = {
    observations: () => previewObservationSources(runtimeRoot).flatMap(source => {
      try {
        const observation = knownTauriObservation(source.path, source.instanceKey);
        return observation ? [observation.snapshot().data] : [];
      } catch (error) {
        if (hasErrorCode(error, "ENOENT")) return [];
        throw error;
      }
    }),
    flags: () => {
      let value: unknown;
      try { value = JSON.parse(readFileSync(flagsPath, "utf8")); }
      catch (error) { if (hasErrorCode(error, "ENOENT")) return {}; throw error; }
      if (!isRecord(value) ||
          (value.fail !== undefined && typeof value.fail !== "boolean") ||
          (value.killTarget !== undefined && typeof value.killTarget !== "boolean") ||
          (value.effect !== undefined && typeof value.effect !== "string")) {
        throw new Error("Invalid Cua fixture flags");
      }
      return { ...(typeof value.fail === "boolean" ? { fail: value.fail } : {}),
        ...(typeof value.killTarget === "boolean" ? { killTarget: value.killTarget } : {}),
        ...(typeof value.effect === "string" ? { effect: value.effect } : {}) };
    },
    recordEvent: event => appendFileSync(eventsPath, JSON.stringify(event) + "\n"),
  };
  return {
    sources,
    writeObservation(instanceKey: string, data: TauriObservation) {
      const source = previewObservationSource({ runtimeRoot, instanceKey });
      mkdirSync(dirname(source.path), { recursive: true });
      return upsertObservation(source.path, TAURI_OBSERVATION, source.instanceKey, data);
    },
    writeFlags(flags: DriverFixtureFlags) { writeFileSync(flagsPath, JSON.stringify(flags)); },
  };
}
