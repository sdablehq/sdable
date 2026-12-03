import { afterEach, expect, test } from "vitest";
import { cdp } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import "./changeWorkspace.scss";

afterEach(async () => {
  await cleanup();
  await cdp().send("Emulation.setEmulatedMedia", { features: [] });
});

test.for(["no-preference", "reduce"] as const)("运行阻塞高亮遵循浏览器减少动态效果偏好：%s", async (reducedMotion) => {
  await cdp().send("Emulation.setEmulatedMedia", {
    features: [{ name: "prefers-reduced-motion", value: reducedMotion }],
  });
  const { getByText } = await render(
    <div className="change-detail-panels">
      <div className="stage-book__page-scroll">
        <section className="change-runtime-attention" data-enter-highlight="true">待处理</section>
      </div>
    </div>,
  );
  const animation = getComputedStyle(getByText("待处理").element());
  expect(animation.animationName).toBe(reducedMotion === "reduce" ? "none" : "change-runtime-attention-enter");
  if (reducedMotion === "no-preference") expect(animation.animationIterationCount).toBe("2");
});
