import { expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { ActionButton } from "./ActionButton";
import { IconButton } from "./IconButton";
import { NewSessionIcon, SearchIcon } from "./icons";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

test.each(["light", "dark"])("共享按钮保留提交行为并区分忙碌和普通禁用，%s", async theme => {
  const host = document.body.appendChild(document.createElement("div"));

  const submit = vi.fn();
  const render = async (busy: boolean, disabled = false) => await renderReact(<form data-theme={theme} onSubmit={event => { event.preventDefault(); submit(); }}>
      <ActionButton purpose="advance" type="submit" busy={busy} disabled={disabled} busyLabel="Saving your changes">
        Save
      </ActionButton>
      <IconButton purpose="assist" label="Search" busy={busy} type="submit"><SearchIcon aria-hidden="true" /></IconButton>
      <IconButton purpose="entry" label="New session" busy={busy}><NewSessionIcon aria-hidden="true" /></IconButton>
      <div className="detail-workspace__header-actions">
        <ActionButton purpose="remove" type="button">Delete</ActionButton>
      </div>
    </form>, { container: host! });
  const save = () => host.querySelector<HTMLButtonElement>(".button-cmp--purpose-advance")!;
  const icon = () => host.querySelector<HTMLButtonElement>(".button-cmp--icon")!;
  const entryIcon = () => host.querySelector<SVGElement>(".button-cmp--purpose-entry svg")!;
  const paint = (button: HTMLButtonElement) => {
    const style = getComputedStyle(button);
    return { color: style.color, background: style.backgroundColor, border: style.borderColor };
  };
  try {
    await render(false);
    const rectangle = save().getBoundingClientRect().toJSON();
    const restingPaint = paint(save());
    const iconPaint = paint(icon());
    const entryIconColor = getComputedStyle(entryIcon()).color;
    const remove = host.querySelector<HTMLButtonElement>(".button-cmp--purpose-remove")!;
    const removeBorder = paint(remove).border;
    await userEvent.hover(remove);
    remove.getAnimations().forEach(animation => animation.finish());
    expect(paint(remove).border).toBe(removeBorder);
    await page.getByRole("button", { name: "Search", exact: true }).click();
    expect(submit).toHaveBeenCalledOnce();
    await userEvent.hover(document.body);
    await render(true);
    await expect.element(page.getByRole("button", { name: "Saving your changes", exact: true })).toBeDisabled();
    expect(save().getBoundingClientRect().toJSON()).toEqual(rectangle);
    expect(save().getAttribute("aria-busy")).toBe("true");
    expect(icon().getAttribute("aria-busy")).toBe("true");
    expect(paint(save()).color).toBe(restingPaint.color);
    expect(paint(save()).background).not.toBe(restingPaint.background);
    expect(paint(save()).border).not.toBe(restingPaint.border);
    expect(paint(icon()).color).not.toBe(iconPaint.color);
    expect(getComputedStyle(entryIcon()).color).toBe(entryIconColor);
    save().click();
    icon().focus();
    expect(document.activeElement).not.toBe(icon());
    await userEvent.keyboard("{Enter}");
    expect(submit).toHaveBeenCalledOnce();

    await render(false, true);
    expect(save().disabled).toBe(true);
    expect(save().getAttribute("aria-busy")).toBeNull();
    await expect.poll(() => paint(save()).color).not.toBe(restingPaint.color);

    await render(false);
    save().focus();
    await userEvent.keyboard("{Enter}");
    expect(submit).toHaveBeenCalledTimes(2);
  } finally {
    await cleanupReact();

  }
});
