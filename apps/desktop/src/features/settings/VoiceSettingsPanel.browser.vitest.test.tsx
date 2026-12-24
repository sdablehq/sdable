import { afterEach, expect, test } from "vitest";
import { page } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { locales } from "../../i18n/locales";
import { applicationStore } from "../../state/application/applicationStore";
import { VoiceSettingsPanel } from "./VoiceSettingsPanel";

const t = locales["zh-CN"];
const button = (name: string) => page.getByRole("button", { name, exact: true });
const mount = () => render(<VoiceSettingsPanel t={t} />);
afterEach(async () => {
  await cleanup();
  clearMocks();
  applicationStore.setState({ voiceModel: null });
});

test("设置下载只准备模型，确认删除前可取消", async () => {
  const actions: string[] = [];
  mockIPC(async (cmd, args) => {
    if (cmd === "get_dictation_model_status") return "missing";
    if (cmd === "start_dictation") {
      actions.push((args as { source: string }).source);
      return { kind: "prepared" };
    }
    if (cmd === "remove_dictation_model") { actions.push("remove"); return "missing"; }
    throw new Error(cmd);
  }, { shouldMockEvents: true });
  await mount();
  await button(t.download).click();
  await expect.element(page.getByText(t.voiceInstalled)).toBeVisible();
  await button(t.delete).click();
  await button(t.cancel).click();
  expect(actions).toEqual(["download"]);
  await button(t.delete).click();
  await button(t.voiceConfirm).click();
  await expect.element(button(t.download)).toBeVisible();
  expect(actions).toEqual(["download", "remove"]);
});

test("切换设置保留进度，取消后恢复下载入口", async () => {
  let complete!: (result: object) => void;
  let starts = 0;
  mockIPC(async (cmd, args) => {
    if (cmd === "get_dictation_model_status") return "missing";
    if (cmd === "start_dictation") {
      starts++;
      (args as { events: { onmessage: (event: object) => void } }).events.onmessage({ kind: "downloading", percent: 42 });
      return new Promise(resolve => { complete = resolve; });
    }
    if (cmd === "control_dictation") { complete({ kind: "cancelled" }); return true; }
    throw new Error(cmd);
  }, { shouldMockEvents: true });
  const first = await mount();
  await button(t.download).click();
  await expect.element(page.getByText(t.voiceProgress(42))).toBeVisible();
  await first.unmount();
  await mount();
  await expect.element(page.getByText(t.voiceProgress(42))).toBeVisible();
  await button(t.cancel).click();
  await expect.element(button(t.download)).toBeVisible();
  expect(starts).toBe(1);
});
