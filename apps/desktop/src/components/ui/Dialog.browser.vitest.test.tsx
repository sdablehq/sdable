import { useState } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { DefinitionPlanDialog } from "../../features/chat/DefinitionPlanDialog";
import { ProjectIntakeDialog } from "../../features/projects/ProjectIntakeDialog";
import { StartupTestDialog } from "../../features/settings/StartupTestDialog";
import type { ProjectStartupTestRun } from "../../types/runtime";
import { locales } from "../../i18n/locales";
import { OperationStatusDialog } from "./OperationStatusDialog";
import { Dialog, DialogBody, DialogCloseButton } from "./Dialog";
import { AgentSelection } from "../agent/AgentModelSelection";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

afterEach(cleanup);

test("selectors use the nearest dialog and return to the page after both dialogs close", async () => {
  const choose = vi.fn();
  function Picker({ label }: { label: string }) {
    return <AgentSelection label={label} agent="" allowEmpty agents={[{ id: "codex", name: "Codex" }]} onChange={choose} />;
  }
  function Layers() {
    const [depth, setDepth] = useState(1);
    return <>
      <Picker label="Page" />
      {depth > 0 && <Dialog className="parent-modal" onClose={() => setDepth(0)}>
        <section className="confirmation-card">
          <Picker label="Parent" />
          <button onClick={() => setDepth(2)}>Open child</button>
          {depth === 2 && <Dialog className="child-modal" onClose={() => setDepth(1)}>
            <section className="confirmation-card"><Picker label="Child" /></section>
          </Dialog>}
        </section>
      </Dialog>}
    </>;
  }
  await render(<Layers />);
  await page.getByRole("button", { name: "Open child" }).click();
  for (const label of ["Child", "Parent", "Page"]) {
    await page.getByRole("combobox", { name: label, exact: true }).click();
    const option = page.getByRole("option", { name: "Codex" });
    await expect.element(option).toBeVisible();
    const owner = option.element().closest("dialog:modal");
    if (label === "Page") expect(owner).toBeNull();
    else expect(owner?.classList.contains(label.toLowerCase() + "-modal")).toBe(true);
    await option.click();
    await vi.waitFor(() => expect(document.querySelector(".model-selector__item")).toBeNull());
    if (label !== "Page") await userEvent.keyboard("{Escape}");
  }
  expect(choose).toHaveBeenCalledTimes(3);
});

test("a presentation dialog mounted with its parent stays inside the modal and can be clicked", async () => {
  const press = vi.fn();
  await render(<Dialog forceModal>
    <Dialog className="nested-confirmation">
      <section className="confirmation-card" role="dialog"><button onClick={press}>Confirm</button></section>
    </Dialog>
  </Dialog>);
  const confirm = page.getByRole("button", { name: "Confirm" });
  await confirm.click();
  expect(press).toHaveBeenCalledOnce();
  expect(confirm.element().closest("dialog:modal")).not.toBeNull();
});

function surface() {
  expect(document.querySelectorAll("body > .dialog-layer")).toHaveLength(1);
  expect(document.querySelectorAll('[role="dialog"]')).toHaveLength(1);
  const card = document.querySelector<HTMLElement>(".dialog-layer > .confirmation-card")!;
  const close = card.querySelector<HTMLButtonElement>(".dialog-close-button")!;
  const bounds = card.getBoundingClientRect();
  const button = close.getBoundingClientRect();
  expect(button.top - bounds.top).toBeCloseTo(12);
  expect(bounds.right - button.right).toBeCloseTo(12);
  expect(bounds.left).toBeGreaterThanOrEqual(0);
  expect(bounds.bottom).toBeLessThanOrEqual(innerHeight);
  expect(card.scrollWidth).toBeLessThanOrEqual(card.clientWidth);
  return { card, close };
}

test("tabbed reading uses the available window and keeps close outside the scrolling text", async () => {
  await page.viewport(380, 460);
  const onClose = vi.fn();
  const tabs = ["第一份方案", "第二份方案", "第三份方案", "第四份方案"].map(label => ({ id: label, label, disabled: false }));
  await render(<DefinitionPlanDialog title={"很长的方案标题".repeat(5)} locale="zh-CN" onClose={onClose}
    plans={{ tabs, id: tabs[0]!.id, select: vi.fn() }}>
    <p>{"方案正文".repeat(500)}</p>
  </DefinitionPlanDialog>);
  const { card, close } = surface();
  expect(card.clientWidth).toBeGreaterThanOrEqual(innerWidth - 30);
  expect(card.querySelector('[role="tablist"]')!.getBoundingClientRect().right).toBeLessThan(close.getBoundingClientRect().left);
  const body = card.querySelector<HTMLElement>(".definition-plan-dialog__scroll")!;
  body.scrollTop = body.scrollHeight;
  expect(body.scrollTop).toBeGreaterThan(0);
  await userEvent.click(surface().close);
  expect(onClose).toHaveBeenCalledOnce();
});

test("closing a compact operation leaves its cancel command alone and reopens on the same failure", async () => {
  await page.viewport(900, 600);
  const onCancel = vi.fn();
  const draw = (busy: boolean) => <OperationStatusDialog identity="install" title="Install" busy={busy}
    t={locales["en-US"]} onCancel={onCancel} cancelLabel="Cancel" error={busy ? null : "Install refused"} />;
  const view = await render(draw(true));
  expect(surface().card.clientWidth).toBeLessThanOrEqual(440);
  await userEvent.click(surface().close);
  expect(document.querySelector(".dialog-layer")).toBeNull();
  await view.rerender(draw(false));
  await userEvent.click(view.container.querySelector("button")!);
  expect(surface().card.innerText).toContain("Install refused");
  expect(surface().card.querySelectorAll('[role="alert"]')).toHaveLength(1);
  expect(onCancel).not.toHaveBeenCalled();
});

test("the shared reader keeps the heading and close control fixed as the body scrolls", async () => {
  await page.viewport(360, 400);
  const onClose = vi.fn();
  await render(<Dialog onClose={onClose} labelledBy="name">
    <section className="confirmation-card">
      <header><h2 id="name">{"An extended title ".repeat(4)}</h2><DialogCloseButton label="Close" onClick={onClose} /></header>
      <DialogBody><p>{"readable text ".repeat(500)}</p></DialogBody>
    </section>
  </Dialog>);
  const { card } = surface();
  const body = card.querySelector<HTMLElement>(".dialog-reading-body")!;
  body.scrollTop = body.scrollHeight;
  expect(body.scrollTop).toBeGreaterThan(0);
  expect(card.scrollHeight).toBe(card.clientHeight);
  await userEvent.click(surface().close);
  expect(onClose).toHaveBeenCalledOnce();
});

test("locked project registration keeps its single modal layer until unmount", async () => {
  const onCancel = vi.fn(), onConfirm = vi.fn();
  const view = await render(<ProjectIntakeDialog pendingPath={"/workspace/".repeat(15)} pendingRebindProjectId={null}
    registering pendingIntakePlan={null} t={locales["zh-CN"]} error={null} onCancel={onCancel} onConfirm={onConfirm} />);
  const layer = document.querySelector<HTMLDialogElement>("dialog.dialog-layer")!;
  await userEvent.keyboard("{Escape}");
  layer.click();
  expect(layer.open).toBe(true);
  expect(onCancel).not.toHaveBeenCalled();
  expect(onConfirm).not.toHaveBeenCalled();
  expect(layer.querySelector(".dialog-close-button")).toBeNull();
  await view.unmount();
  expect(document.querySelector(".dialog-layer")).toBeNull();
});

test("service test keeps prior logs readable across failure and cleanup without cancelling or restarting", async () => {
  await page.viewport(360, 560);
  const t = locales["zh-CN"];
  const onStart = vi.fn(), onCancel = vi.fn(), onClose = vi.fn();
  const run: ProjectStartupTestRun = {
    id: "run", projectId: "project", targetRef: "feature/".repeat(15), selectedServiceIds: ["web"],
    status: "running", phase: "start", setupStdout: "setup output", setupStderr: "", error: null,
    cleanupComplete: false, startedAtMs: 1000, finishedAtMs: null, revision: 1, workspacePath: "/workspace",
    nodes: [{ service: { id: "web", name: "Web", revision: 1, formatVersion: 1,
      bundle: { id: "web", version: "1", digest: "bundle" }, configuration: {}, dependsOnServiceIds: [],
      presentation: "embeddedWeb", timeoutSeconds: 60 }, phase: "start", status: "running", endpoint: null,
      error: null, logs: "service output" }],
  };
  const draw = (run: ProjectStartupTestRun) => <StartupTestDialog initialStep="execution" t={t} targetRefs={[]}
    targetRef="main" running={run.status === "running"} cancelling={false} error={null}
    onStart={onStart} onCancel={onCancel} onClose={onClose}
    view={{ run, configurationCurrent: true, running: run.status === "running", cancelling: false, blockedReason: null, warnings: [] }} />;
  const view = await render(draw(run));
  const { card } = surface();
  const drawer = card.querySelector<HTMLButtonElement>(".progress-drawer button")!;
  expect(drawer.getAttribute("aria-expanded")).toBe("false");
  await userEvent.click(card.querySelector<HTMLButtonElement>('[data-step-id="workspace"] button')!);
  await userEvent.click(drawer);
  expect(card.querySelector(".startup-test__logs")?.textContent).toBe("setup output");
  const failure = { ...run, phase: "cleanup" as const, error: "Service refused", nodes: [
    { ...run.nodes[0]!, status: "failed" as const, error: "Service refused" },
  ] };
  await view.rerender(draw(failure));
  expect(card.querySelector('[aria-current="step"]')?.getAttribute("data-step-id")).toBe("cleanup");
  expect(card.querySelector(".progress-steps__errors")?.textContent).toContain("Web");
  expect(card.querySelector(".startup-test__logs")?.textContent).toBe("setup output");
  await view.rerender(draw({ ...failure, status: "failed", cleanupComplete: true, finishedAtMs: 8000 }));
  expect(card.querySelector(".progress-dialog__elapsed")?.textContent).toBe("7s");
  expect(card.querySelector('[data-step-id="service:web"]')?.getAttribute("data-status")).toBe("failed");
  expect(card.querySelector(".startup-test__logs")?.textContent).toBe("setup output");
  await userEvent.click(card.querySelector<HTMLButtonElement>('[data-step-id="service:web"] button')!);
  expect(card.querySelector(".startup-test__logs")?.textContent).toBe("service output");
  expect(card.querySelectorAll('[role="alert"]')).toHaveLength(1);
  await userEvent.click(surface().close);
  expect(onClose).toHaveBeenCalledOnce();
  expect(onStart).not.toHaveBeenCalled();
  expect(onCancel).not.toHaveBeenCalled();
});
