import { afterEach, expect, test, vi } from "vitest";
import { brandColors } from "@sdable/brand/lockup.ts";
import { cleanup, render } from "vitest-browser-react/pure";
import { locales } from "../../i18n/locales";
import type { Project } from "../../types/project";
import { ProjectLibrary } from "./ProjectLibrary";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

afterEach(cleanup);

test.each(["light", "dark"])("添加项目只在首次添加时强调，%s", async theme => {
  const add = vi.fn();
  const project: Project = {
    id: "notes", name: "Notes", available: true, gitStatus: "existing",
    sourcePath: "/notes", sdablePath: "/notes/.sdable", managementPath: "/managed/notes",
  };
  const library = (projects: Project[], disabled = false) => (
    <div data-theme={theme} data-reduced-motion="true" style={{ "--color-accent": "#244892" } as React.CSSProperties}>
      <ProjectLibrary projects={projects} loading={false} addDisabled={disabled} t={locales["zh-CN"]}
        startupDiagnostics={[]} onAddProject={add} onSelectProject={vi.fn()} onRemoveProject={vi.fn()} />
    </div>
  );
  const view = await render(library([]));
  const button = document.querySelector<HTMLButtonElement>(".project-add-entry")!;
  const icon = button.querySelector("svg")!;
  const clear = "rgba(0, 0, 0, 0)";
  const rgb = (hex: string) => `rgb(${hex.slice(1).match(/../g)!.map(pair => parseInt(pair, 16)).join(", ")})`;
  expect(getComputedStyle(button).backgroundColor).toBe(rgb(brandColors.base));
  expect(getComputedStyle(button).color).toBe(rgb(brandColors.ink));
  expect(getComputedStyle(icon).backgroundColor).toBe(clear);
  expect(getComputedStyle(icon).color).toBe(getComputedStyle(button).color);
  button.click();
  const rect = button.getBoundingClientRect();
  await view.rerender(library([project]));
  await expect.poll(() => getComputedStyle(button).backgroundColor).toBe(clear);
  expect(button.style.getPropertyValue("--action-rest-surface")).toBe("");
  expect(getComputedStyle(button).boxShadow).toContain("inset");
  expect(getComputedStyle(icon).color).toBe(getComputedStyle(button).color);
  expect(button.getBoundingClientRect().toJSON()).toEqual(rect.toJSON());
  button.click();
  await view.rerender(library([project], true));
  button.click();
  expect(add).toHaveBeenCalledTimes(2);
});
