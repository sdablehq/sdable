import { afterEach, expect, test, vi } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { page } from "vitest/browser";
import { useLocale } from "./index";
import { locales } from "./locales";
import { errorLocale } from "../lib/errors";
import { applicationStore } from "../state/application/applicationStore";
import { ProjectLibrary } from "../features/projects/ProjectLibrary";

function Projects() {
  const { t } = useLocale();
  return <ProjectLibrary projects={[]} loading={false} addDisabled={false} t={t} startupDiagnostics={[]}
    onAddProject={vi.fn()} onSelectProject={vi.fn()} onRemoveProject={vi.fn()} />;
}

afterEach(async () => {
  await cleanup();
  vi.restoreAllMocks();
  localStorage.removeItem("sdable.locale");
  applicationStore.setState({ locale: null });
});

test.each([
  ["zh-CN", null, "zh-CN"],
  ["zh-Hant-TW", null, "zh-CN"],
  ["en-GB", null, "en-US"],
  ["fr-FR", null, "en-US"],
  ["zh-HK", "en-US", "en-US"],
  ["de-DE", "invalid", "en-US"],
] as const)("Projects uses system language %s and preference %s", async (system, saved, expected) => {
  vi.spyOn(navigator, "language", "get").mockReturnValue(system);
  if (saved === null) localStorage.removeItem("sdable.locale");
  else localStorage.setItem("sdable.locale", saved);
  await render(<Projects />);
  await expect.element(page.getByText(locales[expected].projectsDescription)).toBeVisible();
  expect(document.documentElement.lang).toBe(expected);
  expect(errorLocale()).toBe(expected);
  expect(localStorage.getItem("sdable.locale")).toBe(saved);
});
