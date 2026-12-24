import assert from "node:assert/strict";
import { test } from "vitest";
import { projectOpenSpecMarkdownForDisplay, projectSpecTitleForDisplay } from "../../../apps/desktop/src/lib/openSpecPresentation.ts";

test("projects OpenSpec structural keywords only for the Chinese display", () => {
  const source = "## ADDED Requirements\n\n### Requirement: 登录\n系统 SHALL 验证凭据。\n\n#### Scenario: 成功\n- **WHEN** 凭据有效\n- **THEN** 系统 MUST 放行\n\n`SHALL` 保持代码。";
  const projected = projectOpenSpecMarkdownForDisplay(source, "zh-CN");
  assert.match(projected, /## 新增验收项/);
  assert.match(projected, /### 验收项：登录/);
  assert.match(projected, /#### 场景：成功/);
  assert.match(projected, /\*\*当\*\*/);
  assert.match(projected, /系统 必须 验证凭据/);
  assert.match(projected, /`SHALL` 保持代码/);
  assert.equal(projectOpenSpecMarkdownForDisplay("## Future Heading", "zh-CN"), "## Future Heading");
  assert.equal(projectOpenSpecMarkdownForDisplay(source, "en-US"), source);
});

test("hides only the conventional terminal Specification suffix in product projections", () => {
  assert.equal(projectSpecTitleForDisplay("Managed execution Specification"), "Managed execution");
  assert.equal(projectSpecTitleForDisplay("Specification registry"), "Specification registry");
  assert.equal(projectSpecTitleForDisplay("Specification"), "Specification");
});
