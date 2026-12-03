import { StrictMode, useState } from "react";
import { beforeEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { render as renderReact } from "vitest-browser-react/pure";
import { flushSync } from "react-dom";
import { Dialog, DialogCloseButton } from "../../../apps/desktop/src/components/ui/Dialog";
import "../../../apps/desktop/src/styles/app.scss";


let container: HTMLDivElement | undefined;
beforeEach(() => () => {
  container = undefined;
});

async function mount() {
  const close = vi.fn();
  const save = vi.fn();
  function Reader() {
    const [open, setOpen] = useState(false);
    const [revision, setRevision] = useState(0);
    return <>
      <textarea aria-label="普通输入" defaultValue="普通草稿" />
      <button onClick={() => setOpen(true)}>方案</button>
      {open && <Dialog onClose={() => { close(); setOpen(false); }} labelledBy="plan-title">
        <section className="confirmation-card">
          <h2 id="plan-title">当前方案</h2>
          <DialogCloseButton label="关闭" onClick={() => { close(); setOpen(false); }} />
          <textarea aria-label="修改意见" defaultValue="原方案意见" />
          <button onClick={() => setRevision(value => value + 1)}>更新阅读状态 {revision}</button>
          <button onClick={save}>保存</button>
        </section>
      </Dialog>}
    </>;
  }
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<StrictMode><Reader /></StrictMode>, { container: container! });
  const trigger = container.querySelector<HTMLButtonElement>("button")!;
  const open = () => { trigger.focus(); flushSync(() => trigger.click()); };
  return { trigger, open, close, save };
}

test("reading modal constrains focus, keeps the Composer independent and restores the trigger on Escape", async () => {
  const scene = await mount();
  scene.open();
  const dialog = document.querySelector<HTMLDialogElement>("dialog.dialog-layer")!;
  expect(dialog.matches(":modal")).toBe(true);
  expect(dialog.contains(document.activeElement)).toBe(true);
  const composer = container!.querySelector<HTMLTextAreaElement>("textarea")!;
  composer.focus();
  expect(dialog.contains(document.activeElement)).toBe(true);
  const editor = dialog.querySelector<HTMLTextAreaElement>("textarea")!;
  dialog.querySelector<HTMLButtonElement>("button")!.focus();
  await userEvent.tab();
  expect(document.activeElement).toBe(editor);
  editor.value = "仍属于原方案";
  const update = [...dialog.querySelectorAll("button")].find(button => button.textContent?.startsWith("更新阅读状态"))!;
  flushSync(() => update.click());
  expect(editor.value).toBe("仍属于原方案");
  expect(document.activeElement).toBe(editor);
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => document.querySelector("dialog.dialog-layer")).toBeNull();
  expect(document.activeElement).toBe(scene.trigger);
  expect(composer.value).toBe("普通草稿");
  expect(scene.close).toHaveBeenCalledTimes(1);
  expect(scene.save).not.toHaveBeenCalled();
});

test("closing and reopening the reader changes no domain action and has no hidden focus owner", async () => {
  const scene = await mount();
  expect(document.querySelector("dialog.dialog-layer")).toBeNull();
  scene.open();
  flushSync(() => document.querySelector<HTMLDialogElement>("dialog.dialog-layer")!.click());
  expect(document.querySelector("dialog.dialog-layer")).toBeNull();
  expect(document.activeElement).toBe(scene.trigger);
  scene.open();
  const dialog = document.querySelector<HTMLDialogElement>("dialog.dialog-layer")!;
  expect(dialog.matches(":modal")).toBe(true);
  flushSync(() => dialog.querySelector<HTMLButtonElement>("button")!.click());
  expect(scene.close).toHaveBeenCalledTimes(2);
  expect(scene.save).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(scene.trigger);
});
