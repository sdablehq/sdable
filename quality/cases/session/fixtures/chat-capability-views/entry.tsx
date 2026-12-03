import {
  changeFixture,
  actionExecutionFixture,
  agentTurnFixture,
} from "../../../../fixtures/data/domain-data";
import { useState } from "react";
import { render } from "vitest-browser-react/pure";
import { DefinitionReview } from "@desktop/features/chat/DefinitionReview";
import { ActionExecutionCard } from "@desktop/features/chat/ActionExecutionCard";
import { CreatedChangeCard } from "@desktop/features/chat/CreatedChangeCard";
import { ChatTurnCapabilities } from "@desktop/features/chat/ChatTurnCapabilities";
import { showDefinitionExecution } from "@desktop/features/chat/definitionExecutionPresentation";
import "@desktop/styles/app.scss";
import "@desktop/styles/button-surfaces.scss";

export function mountFixture(container: HTMLElement) {
  const change = changeFixture({
    stage: "Ready",
    id: "c",
    projectId: "p",
    title: "Change 示例",
  });
  const turn = agentTurnFixture({
    status: "completed",
    id: "t",
    sessionId: "s",
    eventId: "confirmed",
    actionExecutionId: "e",
    phase: "terminal",
    startedAtMs: 1,
  });
  const readyBasis = {
    projectId: "p",
    changeId: "c",
    sourceTurnId: turn.id,
    revision: change.revision,
    title: change.title,
  };
  const definition = actionExecutionFixture({
    projectId: "p",
    id: "definition",
    kind: "defineChange",
    status: "completed",
    confirmationBasis: "proposal",
    steps: [
      { key: "recordDescription", status: "completed" },
      { key: "validate", status: "completed" },
    ],
    outputs: [{ kind: "file", label: "spec.md" }],
  });
  function Harness() {
    const [confirmed, setConfirmed] = useState(false);
    const [opened, setOpened] = useState(false);
    const locale = "zh-CN";
    const actualDefinition = { ...definition, status: "active" as const };
    const introduction = "介绍的第一段。\n\n完整介绍包含后续段落和验收背景。";
    return (
      <main style={{ maxWidth: 720, margin: "24px auto", padding: 16 }}>
        <button onClick={() => setConfirmed(true)}>确认</button>
        <DefinitionReview
          locale={locale}
          review={{
            version: 1,
            locale,
            description: "只调整聊天能力展示。",
            documents: {
              proposal: "## Why\n让结果直接可读。",
              specs: [
                {
                  capability: "agent-conversation",
                  content:
                    "### Requirement: 可读证据\n系统 SHALL 展示来源明确的截图。",
                },
              ],
              design: "共享视觉，不共享业务状态。",
              tasks: "- [ ] 验证成功、失败与恢复路径。",
            },
          }}
        />
        {showDefinitionExecution("proposal", definition) && (
          <ActionExecutionCard execution={definition} locale="zh-CN" />
        )}
        {confirmed && (
          <ActionExecutionCard
            execution={actualDefinition}
            locale={locale}
            collapseCompleted
          />
        )}
        {confirmed && (
          <CreatedChangeCard
            result={{
              id: "created",
              projectId: "p",
              title: locale === "zh-CN" ? "Change 示例" : "Change example",
              introduction,
            }}
            locale={locale}
            onOpen={() => setOpened(true)}
          />
        )}
        <ChatTurnCapabilities
          turn={turn}
          sessionId="s"
          change={change}
          readyBasis={readyBasis}
          captures={[]}
          locale={locale}
          onOpen={() => setOpened(true)}
        />
        {opened && <p role="status">已导航到验收位置（合成夹具）</p>}
      </main>
    );
  }
  return render(<Harness />, { container });
}
