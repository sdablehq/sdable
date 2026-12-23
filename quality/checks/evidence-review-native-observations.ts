import { expect as playwrightExpect } from "@playwright/test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, realpathSync, renameSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import type { EvidenceReviewDetail } from "../../apps/desktop/src/types/evidenceReview.ts";
import type { NativeReviewFixture } from "../fixtures/native/evidence-review-native-fixture.ts";
import { evaluate, invoke } from "./native-webdriver.ts";

export interface ReviewNativeUi {
  endpoint: string; id: string; evidenceDirectory: string;
  tool: (name: string, args: Record<string, unknown>, guard?: (nativeState: Record<string, unknown>) => void) => Promise<void>;
  screenshot: (name: string) => Promise<void>;
}

async function until(ui: ReviewNativeUi, description: string, script: string, args: unknown[] = [], timeout = 30_000) {
  await playwrightExpect.poll(
    () => evaluate<boolean>(ui.endpoint, ui.id, script, args),
    { timeout, intervals: [150], message: `Native UI did not reach ${description}` },
  ).toBeTruthy();
}

async function click(ui: ReviewNativeUi, selector: string, text?: string) {
  await until(ui, `control ${selector} ${text ?? ""}`, `
    const node = [...document.querySelectorAll(arguments[0])].find(item =>
      (!arguments[1] || item.textContent.includes(arguments[1])) && item.getClientRects().length);
    if (!node) return false; node.click(); return true;
  `, [selector, text ?? null]);
}

async function openReview(ui: ReviewNativeUi, reviewId: string, trigger = ".reviewer-review-trigger") {
  await until(ui, "persisted review entry", `
    const button = [...document.querySelectorAll(arguments[0])]
      .find(item => item.getClientRects().length);
    if (!button) return false;
    window.__reviewTrigger = button; button.click(); return true;
  `, [trigger]);
  await until(ui, "exact review popover content", `return document.querySelector('.reviewer-review-popover article')?.dataset.reviewSessionId === arguments[0];`, [reviewId]);
  await evaluate(ui.endpoint, ui.id, `
    for (const details of document.querySelectorAll('.reviewer-review-popover .evidence-review-materials, .reviewer-review-popover .evidence-review-preview, .reviewer-review-popover .evidence-review-raw')) {
      if (!details.open) details.querySelector('summary').click();
    }
  `);
  await until(ui, "raw persisted result", "return Boolean(document.querySelector('.reviewer-review-popover .evidence-review-raw pre')); ");
  return evaluate<EvidenceReviewDetail>(ui.endpoint, ui.id, "return JSON.parse(document.querySelector('.reviewer-review-popover .evidence-review-raw pre').textContent);");
}

async function closeButton(ui: ReviewNativeUi) {
  await click(ui, '.reviewer-review-popover button', "Close");
  await until(ui, "closed review popover", "return !document.querySelector('.reviewer-review-popover');");
}

export async function observeReviewUi(ui: ReviewNativeUi, fixture: NativeReviewFixture, projectPath: string, expected: EvidenceReviewDetail) {
  const reviewer = fixture.sessions.find(item => item.role === "reviewer")!;
  const worker = fixture.sessions.find(item => item.role === "worker")!;
  const reviewTitles = fixture.sessions.filter(item => item.role !== "worker").map(item => item.title);
  await invoke(ui.endpoint, ui.id, "set_global_setup_guide_completed", { completed: true });
  await until(ui, "registered temporary Project", `
    const item = [...document.querySelectorAll('.project-item')].find(button => button.querySelector('small')?.textContent === arguments[0]);
    if (!item) return false; item.click(); return true;
  `, [projectPath], 120_000);
  await click(ui, ".chat-change-group__title", fixture.changeTitle);
  await click(ui, '[role="tab"]', "Requirements & review");
  await until(ui, "authored code and Requirement summaries", `
    return document.querySelector('.change-code-review__summary')?.textContent === arguments[0]
      && document.querySelector('.execution-verification__reason .requirement-review__summary')?.textContent === arguments[1];
  `, [expected.codebase?.summary, expected.verdicts?.[0]?.summary]);
  assert.equal(await evaluate(ui.endpoint, ui.id, `
    return !document.querySelector('.execution-verification__requirement .evidence-review-entry')
      && !document.querySelector('.execution-verification__reason > details, .requirement-evidence__explanation')
      && Boolean(document.querySelector('.execution-verification__reason button'));
  `), true);
  await ui.screenshot("requirement-authored-summaries.png");
  const codeReviewAction = ".change-code-review .change-code-review__action";
  assert.deepEqual(await openReview(ui, reviewer.id, codeReviewAction), expected);
  const preview = await evaluate<string>(ui.endpoint, ui.id, "return document.querySelector('.reviewer-review-popover .evidence-review-preview').textContent;");
  for (const fact of ["Available Preview", "Unavailable Preview", "Unknown Preview", "Available", "Unavailable", "Unknown", "running"]) assert.ok(preview.includes(fact), fact);
  assert.ok(!preview.includes("Project configuration at review") && !preview.includes("Frozen selection") && !preview.includes("Resolved selection"));
  assert.equal(await evaluate(ui.endpoint, ui.id, "return document.querySelector('.reviewer-review-popover .evidence-review-codebase')?.textContent.includes('scoped code review requests an implementation change');"), true);
  assert.equal(await evaluate(ui.endpoint, ui.id, "return document.querySelector('.reviewer-review-popover .evidence-review-reason')?.textContent.includes('independent native execution evidence');"), true);
  await evaluate(ui.endpoint, ui.id, "window.__reviewFocusBeforeTab = document.activeElement;");
  await ui.tool("press_key", { key: "tab", delivery_mode: "background" });
  const tabLanded = await evaluate<boolean>(ui.endpoint, ui.id, "return document.activeElement !== window.__reviewFocusBeforeTab;");
  if (!tabLanded) await ui.tool("press_key", { key: "tab", delivery_mode: "foreground" });
  assert.equal(await evaluate(ui.endpoint, ui.id, "return document.activeElement !== window.__reviewFocusBeforeTab;"), true);
  await ui.screenshot("historical-formal-review.png");
  await ui.tool("press_key", { key: "escape", delivery_mode: "background" });
  if (await evaluate(ui.endpoint, ui.id, "return Boolean(document.querySelector('.reviewer-review-popover'));")) {
    await ui.tool("press_key", { key: "escape", delivery_mode: "foreground" });
  }
  await until(ui, "Escape close and focus restoration", "return !document.querySelector('.reviewer-review-popover') && document.activeElement === window.__reviewTrigger;");
  assert.deepEqual(await openReview(ui, reviewer.id, codeReviewAction), expected);
  await observeResourceReadRetry(ui, fixture, expected);
  await closeButton(ui);

  await click(ui, ".global-work-item", worker.title);
  await until(ui, "worker composer", "return Boolean(document.querySelector('.assistant-composer textarea'));");
  assert.equal(await evaluate(ui.endpoint, ui.id, `
    return !document.querySelector('.subagent-sessions-trigger, .reviewer-review-trigger, .global-work-item--subagent')
      && [...document.querySelectorAll('.global-work-item__title')].every(item => !arguments[0].includes(item.textContent.trim()));
  `, [reviewTitles]), true);
  await ui.screenshot("requester-without-review-entry.png");
  return { entries: ["code-summary"], authoredSummariesAndVisibleDetails: true, frozenResult: true,
    nativeTabAndEscape: true, focusRestored: true, historicalReviewerHasNoConversationEntry: true,
    retry: "manual fixture image restoration followed by real Host reread" };
}

async function observeResourceReadRetry(ui: ReviewNativeUi, fixture: NativeReviewFixture, expected: EvidenceReviewDetail) {
  const resource = realpathSync(fixture.resourcePath);
  assert.equal(dirname(resource), realpathSync(fixture.resourceDirectory), "fault injection must own exactly one fixture image");
  assert.ok(resource.includes("/com.sdable.desktop.reviewtest."), "ordinary App resources are refused");
  const original = readFileSync(resource);
  const digest = createHash("sha256").update(original).digest("hex");
  const retained = `${resource}.native-review-${process.pid}.retained`;
  const faultReceipt = { boundary: "fixture-only missing image; manual restoration is not product automatic repair", resource, sha256: digest };
  writeFileSync(join(ui.evidenceDirectory, "fixture-read-fault.json"), JSON.stringify(faultReceipt, null, 2));
  renameSync(resource, retained);
  try {
    await click(ui, ".reviewer-review-popover__read button", "Read again");
    await until(ui, "real Host image read failure", "return document.querySelector('.reviewer-review-popover')?.textContent.includes('The latest read failed. The last read record remains below.');");
    assert.deepEqual(await evaluate(ui.endpoint, ui.id, "return JSON.parse(document.querySelector('.reviewer-review-popover .evidence-review-raw pre').textContent);"), expected);
    await ui.screenshot("read-failure-retains-result.png");
  } finally {
    renameSync(retained, resource);
    assert.equal(createHash("sha256").update(readFileSync(resource)).digest("hex"), digest, "fixture original bytes must be restored");
  }
  await click(ui, ".reviewer-review-popover__read button", "Read again");
  await until(ui, "successful explicit reread", "return !document.querySelector('.reviewer-review-popover')?.textContent.includes('The latest read failed.') && !document.querySelector('.reviewer-review-popover__read button').disabled;");
  assert.deepEqual(await evaluate(ui.endpoint, ui.id, "return JSON.parse(document.querySelector('.reviewer-review-popover .evidence-review-raw pre').textContent);"), expected);
  assert.equal(await evaluate(ui.endpoint, ui.id, "return [...document.querySelectorAll('.reviewer-review-popover .evidence-review-materials, .reviewer-review-popover .evidence-review-preview, .reviewer-review-popover .evidence-review-raw')].every(node => node.open);"), true);
  await ui.screenshot("read-retry-restored.png");
}
