import { afterEach, expect, test, vi } from "vitest";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { useRef } from "react";
import { AssistantRuntimeProvider, MessagePrimitive, ThreadPrimitive, useExternalStoreRuntime } from "@assistant-ui/react";
import { AssistantMessages } from "./AssistantMessages";
import { AssistantMarkdown } from "./AssistantMarkdown";
import { AssistantActivity } from "./AssistantActivity";
import { SessionPresentationIndex, advanceSessionPresentation, type SessionPresentationInputs } from "./presentation/sessionIndex";
import { toThreadMessage } from "./presentation/threadMessage";
import { useMaterializedWindow } from "./presentation/useMaterializedWindow";
import { chatViewState } from "./presentation/viewState";
import { presentationWorkMetrics as work, resetPresentationWorkMetrics } from "./presentation/workMetrics";
import { historyWorkMetrics as history, resetHistoryWorkMetrics } from "../projects/history/historyWorkMetrics";
import { structureDelta, structureDisplay, structureExtra, structureFields, structureHistory, structureInputs, structurePart } from "../../../../../quality/fixtures/data/session-structure-work";
import { zhCN } from "../../i18n/locales/zh-CN";
import type { SessionEvent } from "../../types/session";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

type Index = SessionPresentationIndex<ReturnType<typeof toThreadMessage>>;
function Consumers({ inputs, scope, observe }: { inputs: SessionPresentationInputs; scope: object; observe(index: Index): void }) {
  const index = useRef<Index | null>(null), viewport = useRef<HTMLDivElement | null>(null);
  const follow = useRef<(() => void) | null>(null), readiness = useRef<(() => boolean) | null>(null);
  const view = chatViewState(scope);
  index.current = advanceSessionPresentation(index.current, toThreadMessage, inputs, true, scope);
  const current = index.current; observe(current);
  const window = useMaterializedWindow(current.events, scope, view, index);
  const runtime = useExternalStoreRuntime<SessionEvent>({ messages: window.messages, convertMessage: window.convert,
    isRunning: true, onNew: async () => {} });
  return <AssistantRuntimeProvider runtime={runtime}><ThreadPrimitive.Root className="assistant-thread" style={{ height: 320 }}>
    <ThreadPrimitive.ViewportProvider><div className="assistant-thread__viewport" ref={viewport} style={{ overflowAnchor: "none" }}>
        <AssistantMessages displayIds={window.displayIds} scope="structure" viewport={viewport} followOutput={follow}
          version={current.messageRenderVersion} viewState={view} onWindowChange={window.select} readiness={readiness} onWindowReady={() => {}}>
          {({ message }) => <MessagePrimitive.Root className="assistant-message" data-reading-message={message.id}>
            <MessagePrimitive.Parts>{({ part }) => part.type === "text" ? <AssistantMarkdown generating={false} />
              : part.type === "tool-call" ? <AssistantActivity {...part} copy={zhCN} disclosure={{
                groupOpen: () => view.groups.get(message.id) ?? false,
                setGroupOpen: open => { view.groups.set(message.id, open); },
                itemOpen: id => view.items.get(id) ?? false,
                setItemOpen: (id, open) => { view.items.set(id, open); },
              }} /> : null}</MessagePrimitive.Parts>
            {current.insertionsForMessage.get(message.id)?.map(slot => <div key={slot.id} data-structure-slot={slot.id}>{slot.id}</div>)}
          </MessagePrimitive.Root>}
        </AssistantMessages>
    </div></ThreadPrimitive.ViewportProvider>
  </ThreadPrimitive.Root></AssistantRuntimeProvider>;
}
let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   host = undefined; });
const frame = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));

for (const field of structureFields) test.each([100, 1000])(
  `%i messages: ${field} keeps structural work at the tail and old reading intact`, async length => {
    let events = structureHistory(length);
    const anchorId = `m${Math.floor(length / 2)}`;
    events[Math.floor(length / 2)]!.parts.push({ ...structurePart("kept-tool", ""), kind: "toolCall", toolName: "Read", arguments: "{}", result: "kept result" });
    const scope = {}, view = chatViewState(scope);
    view.following = false; view.anchor = { messageId: anchorId, offset: 0 };
    let index: Index | null = null;
    let extra: Partial<SessionPresentationInputs> = {};
    host = document.body.appendChild(document.createElement("div"));
    const observe = (value: Index) => { index = value; };
    const draw = async () => await renderReact(<Consumers inputs={structureInputs(events, extra)} scope={scope} observe={observe} />, { container: host! });
    await draw();
    await expect.poll(() => host!.textContent, { timeout: 8_000 }).toContain(`message ${Math.floor(length / 2)}`);
    await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
    const disclosure = host!.querySelector<HTMLDetailsElement>(`[data-reading-message="${anchorId}"] details`)!;
    expect(disclosure).not.toBeNull();
    flushSync(() => disclosure.querySelector<HTMLElement>("summary")!.click());
    await vi.waitFor(() => expect(disclosure.open).toBe(true));
    await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
    events = structureDelta(events); await draw(); await frame();
    const viewport = host!.querySelector<HTMLElement>(".assistant-thread__viewport")!;
    const anchor = host!.querySelector<HTMLElement>(`[data-reading-message="${anchorId}"]`)!;
    const offset = anchor.getBoundingClientRect().top - viewport.getBoundingClientRect().top;
    const nodes = new Map([...host!.querySelectorAll<HTMLElement>("[data-reading-message]")].map(node => [node.dataset.readingMessage!, node]));
    extra = structureExtra(field, events.at(-1)!.eventId);
    for (const phase of ["same-frame", "continued", "metadata", "continued-metadata"] as const) {
      if (phase === "metadata") extra = structureExtra(field, events.at(-1)!.eventId, true);
      resetPresentationWorkMetrics(); resetHistoryWorkMetrics();
      if (phase !== "metadata") events = structureDelta(events);
      await draw(); await frame();
      const sample = { owners: work.presentationOwnerVisits, copies: work.timelineEntriesCopied,
        directory: work.displayIdentityVisits, rows: work.rowBuildVisits, sdkInput: work.sdkInputSlotsRead,
        renders: work.messageRenderIds, sourceReads: history.slotsRead, sourceCopies: history.slotsCopied };
      console.log("browser structure work", length, field, phase, JSON.stringify(sample));
      expect(sample.owners).toBeLessThanOrEqual(4);
      expect(sample.copies).toBeLessThanOrEqual(160);
      expect(sample.directory).toBeLessThanOrEqual(4);
      expect(sample.rows).toBeLessThanOrEqual(2);
      expect(sample.sdkInput).toBeGreaterThan(0); expect(sample.sdkInput).toBeLessThanOrEqual(256);
      expect(sample.renders.filter(id => nodes.has(id))).toEqual([]);
      for (const [id, node] of nodes) expect(host!.querySelector(`[data-reading-message="${id}"]`)).toBe(node);
      expect(disclosure.open).toBe(true);
      expect(Math.abs(anchor.getBoundingClientRect().top - viewport.getBoundingClientRect().top - offset)).toBeLessThanOrEqual(2);
      const fresh = new SessionPresentationIndex(toThreadMessage, true).update(structureInputs(events, extra));
      expect(structureDisplay(index!.events)).toEqual(structureDisplay(fresh.events));
      expect([...index!.messageDirectory.ids]).toEqual([...fresh.messageDirectory.ids]);
      expect([...index!.insertionsForMessage]).toEqual([...fresh.insertionsForMessage]);
    }
    viewport.scrollTop = viewport.scrollHeight; viewport.dispatchEvent(new Event("scroll"));
    await expect.poll(() => host!.textContent, { timeout: 8_000 }).toContain(field === "revisionAnchors" ? "before" : "after more");
    if (field === "insertions") {
      await vi.waitFor(() => expect(host!.querySelector('[data-structure-slot="slot-new"]')).not.toBeNull());
      const tailNodes = new Map([...host!.querySelectorAll<HTMLElement>("[data-reading-message]")].map(node => [node.dataset.readingMessage!, node]));
      const directory = index!.messageDirectory;
      extra = { ...extra, insertions: extra.insertions!.map(slot => ({ ...slot, id: "slot-visible-update" })) };
      resetPresentationWorkMetrics(); resetHistoryWorkMetrics();
      await draw(); await frame();
      await vi.waitFor(() => expect(host!.querySelector('[data-structure-slot="slot-visible-update"]')).not.toBeNull());
      expect(host!.querySelector('[data-structure-slot="slot-new"]')).toBeNull();
      expect(index!.messageDirectory).toBe(directory);
      expect(work.displayIdentityVisits).toBe(0); expect(work.rowBuildVisits).toBe(0);
      expect(work.messageRenderIds.some(id => index!.ownerByMessage.get(id) === events.at(-1)!.eventId)).toBe(true);
      expect(work.messageRenderIds.filter(id => index!.ownerByMessage.get(id) !== events.at(-1)!.eventId)).toEqual([]);
      for (const [id, node] of tailNodes) expect(host!.querySelector(`[data-reading-message="${id}"]`)).toBe(node);
      console.log("visible insertion metadata", length, JSON.stringify({ directory: work.displayIdentityVisits,
        rows: work.rowBuildVisits, renders: work.messageRenderIds, sdkInput: work.sdkInputSlotsRead }));
    }
  });
