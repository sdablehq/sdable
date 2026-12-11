import { afterEach, expect, test, vi } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { Terminal } from "@xterm/xterm";
import { TerminalView } from "./TerminalView";
function captureTerminals() {
  const terminals: Terminal[] = [];
  const open = Terminal.prototype.open;
  vi.spyOn(Terminal.prototype, "open").mockImplementation(function (this: Terminal, element: HTMLElement) {
    terminals.push(this);
    open.call(this, element);
  });
  return terminals;
}

function viewport(terminal: Terminal | undefined) {
  if (!terminal) return "";
  const buffer = terminal.buffer.active;
  const lines: string[] = [];
  for (let index = buffer.baseY; index < buffer.baseY + terminal.rows; index += 1) lines.push(buffer.getLine(index)?.translateToString(true) ?? "");
  return lines.join("\n").trim();
}

function renderSnapshot(text: string) {
  return renderReact(<TerminalView source={{ mode: "snapshot", id: "snapshot", text }} label="terminal" />,
    { container: document.body.appendChild(document.createElement("div")) });
}

afterEach(async () => {
  await cleanupReact();
  vi.restoreAllMocks();
  document.documentElement.removeAttribute("data-theme");
});

test("terminal view renders control sequences instead of the escape text", async () => {
  const terminals = captureTerminals();
  await renderSnapshot("start\rdone\n\u001b[31mred\u001b[0m\n");
  await expect.poll(() => viewport(terminals[0])).toContain("done");
  expect(viewport(terminals[0])).toContain("red");
  expect(viewport(terminals[0])).not.toContain("start");
  expect(viewport(terminals[0])).not.toContain("\u001b[31m");
});

test("terminal view applies a clear sequence while the source text stays available for copying", async () => {
  const terminals = captureTerminals();
  const text = "old output\n\u001b[2Jcleared\n";
  await renderSnapshot(text);
  await expect.poll(() => viewport(terminals[0])).toContain("cleared");
  expect(viewport(terminals[0])).not.toContain("old output");
});

test("terminal view keeps xterm's own foreground, background and selection colors", async () => {
  const terminals = captureTerminals();
  await renderSnapshot("plain output\n");
  await expect.poll(() => terminals.length).toBe(1);
  expect(terminals[0]!.options.theme?.background).toBeUndefined();
  expect(terminals[0]!.options.theme?.foreground).toBeUndefined();
  expect(terminals[0]!.options.theme?.selectionBackground).toBeUndefined();
});

test("terminal selection stays available under both app themes without Sdable color overrides", async () => {
  const terminals = captureTerminals();
  await renderSnapshot("selected terminal text\nsecond line for contrast\n");
  await expect.poll(() => terminals.length).toBe(1);
  const terminal = terminals[0]!;
  for (const theme of ["light", "dark"]) {
    document.documentElement.dataset.theme = theme;
    terminal.selectAll();
    await expect.poll(() => terminal.getSelection()).toContain("selected terminal text");
    expect(terminal.options.theme?.background).toBeUndefined();
    expect(terminal.options.theme?.foreground).toBeUndefined();
    expect(terminal.options.theme?.selectionBackground).toBeUndefined();
  }
});
