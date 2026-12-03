import { setInterval as interval } from "node:timers/promises";
import { processIdentity } from "@sdable/service-runtime/process-group";
import { writeFileSync } from "node:fs";
import type { CuaDriverLike, ToolResult } from "@trycua/cua-driver";
import type { CallToolResult } from "@modelcontextprotocol/sdk/types.js";
import { isRecord } from "../../contracts/value.ts";
import { cuaFixtureSources, type CuaFixtureSources } from "./cua-driver-source.ts";

type FixtureDriver = Pick<CuaDriverLike, "metadata" | "callTool" | "endSession" | "shutdown"> & { uniffiDestroy(): void };

type FixtureEnvelope = Pick<CallToolResult, "structuredContent" | "isError" | "_meta"> & { content?: CallToolResult["content"] };

function toolResult(envelope: FixtureEnvelope): ToolResult {
  return {
    text: envelope.content?.filter(item => item.type === 'text').map(item => item.text).join('\n') ?? '',
    images: [], ...(envelope.structuredContent === undefined
      ? {} : { structuredJson: JSON.stringify(envelope.structuredContent) }),
    isError: envelope.isError === true, degraded: false,
    rawJson: JSON.stringify(envelope),
  };
}

export const DriverError = { instanceOf: (_value: unknown): _value is Error => false };

export function createFixtureDriver(sources: CuaFixtureSources): FixtureDriver {
  return {
      async metadata() {
        return { driverVersion: '0.28.2', contractVersion: 'fixture', toolsListSchemaVersion: 'fixture', capabilityVersion: 'fixture', mcpProtocolVersion: 'fixture', embedded: true, hostBundleId: 'com.sdable.desktop', pid: process.pid };
      },
      async callTool(name, argumentsJson, options) {
        const args: unknown = JSON.parse(argumentsJson);
        if (!isRecord(args)) throw new Error("Fixture tool arguments must be an object");
        sources.recordEvent({ name, args });
        if (name === 'fixture_hang') {
          if (!options) throw new Error('Fixture hang requires a cancellation signal');
          options.signal.throwIfAborted();
          return new Promise((_, reject) => {
            options.signal.addEventListener('abort', () => reject(options.signal.reason), { once: true });
          });
        }
        if (name === 'fixture_throw') throw new Error('fixture transport lost');
        if (name === 'fixture_raw') return toolResult({
          content: [
            { type: 'text', text: 'bounded resource rejected' },
            { type: 'image', data: 'abc', mimeType: 'image/png', annotations: { priority: 1 } },
          ],
          structuredContent: { effect: 'unverifiable', error: 'bounded_resource_outside_manifest' },
          isError: true, _meta: { opaque: { nested: true } },
        });
        const test = sources.flags();
        if (test.fail) return toolResult({ isError: true, content: [{ type: 'text', text: 'fixture driver failure' }] });
        const records = sources.observations();
        let structuredContent: Record<string, unknown>;
        if (name === 'health_report') structuredContent = {
          schema_version: '1', platform: 'darwin', driver_version: '0.28.2',
          checks: ['binary_version','platform_supported','session_active','bundle_identity','tcc_accessibility','tcc_screen_recording','ax_capability']
            .map(check => ({ name: check, status: 'pass', data: { bundle_identifier: 'com.sdable.desktop' } })),
        };
        else if (name === 'list_windows') structuredContent = { windows: records.map((record, index) => ({
          window_id: 42 + index, pid: record.pid, title: record.windowTitle,
          layer: 0, bounds: { x: 0, y: 0, width: 10, height: 10 },
        })) };
        else if (name === 'get_window_state') {
          if (typeof args.screenshot_out_file === "string") {
            const bytes = Buffer.alloc(33);
            Buffer.from([137,80,78,71,13,10,26,10]).copy(bytes);
            bytes.write('IHDR', 12); bytes.writeUInt32BE(10, 16); bytes.writeUInt32BE(10, 20);
            writeFileSync(args.screenshot_out_file, bytes);
            if (test.killTarget) {
              if (typeof args.pid !== 'number') throw new Error('Fixture screenshot requires a pid');
              const pid = args.pid;
              const identity = processIdentity(pid);
              process.kill(pid, 'SIGTERM');
              const waitSignal = AbortSignal.timeout(100);
              try {
                if (processIdentity(pid)?.started === identity?.started && identity !== null) {
                  for await (const _tick of interval(5, undefined, { signal: waitSignal })) {
                    if (processIdentity(pid)?.started !== identity.started) break;
                  }
                }
              } catch (error) {
                if (!(error instanceof Error && error.name === "AbortError" && waitSignal.aborted && error.cause === waitSignal.reason)) throw error;
              }
              if (identity !== null && processIdentity(pid)?.started === identity.started) {
                throw new Error('Fixture screenshot target did not exit');
              }
            }
          }
          structuredContent = { elements: [{ element_index: 0, role: 'AXWindow', depth: 0 }] };
        } else structuredContent = { effect: test.effect ?? 'confirmed' };
        return toolResult({ structuredContent });
      },
      async endSession() {
        sources.recordEvent({ event: 'endSession' });
        return { session: 'implicit', active: false };
      },
      async shutdown() {},
      uniffiDestroy() {},
  };
}

export const CuaDriver = {
  connect(root: string): FixtureDriver { return createFixtureDriver(cuaFixtureSources(root).sources); },
};
