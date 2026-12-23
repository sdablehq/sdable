import { useProjectScope } from "../../state/project/useProjectStore";
import { useProjectPlanEntry } from "./useProjectPlanEntry";
import { useSessionNavigation } from "./useSessionNavigation";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Locale, Translation } from "../../i18n/locales";
import type { AgentSession } from "../../types/session";
import { ChatWorkspace } from "../chat/ChatWorkspace";
import { ReadOnlyConversation } from "./ReadOnlyConversation";

type Props = { active?: boolean; session: AgentSession; locale: Locale; t: Translation; onReturn: () => void };

export function SubagentDetail({ active = true, session: selected, locale, t, onReturn }: Props) {
  const scope = useProjectScope(selected.projectId);
  const navigation = useSessionNavigation(scope, selected.id, active);
  const session = navigation.value && navigation.value.session.revision > selected.revision ? navigation.value.session : selected;
  const projectPlanEntry = useProjectPlanEntry(scope, session, active);
  return <ChatWorkspace active={active} scope={session.subject?.kind === "change" ? "change" : "global"} changeContext={null} title={session.title ?? t.untitledSession} chatLabel={t.discussion} backNavigation={<button type="button" className="workspace-view-back" onClick={onReturn} aria-label={t.back}><span aria-hidden="true">←</span></button>} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="" projectPlanEntry={projectPlanEntry} sessionViews={navigation.value?.sessionViews ?? []} workRoundLabel={t.workRoundProgress} actionsLabel={t.sessionActions} closeLabel={t.close}>
    {navigation.error != null && <div role="status"><ErrorProjection error={navigation.error} locale={locale} /><ActionButton purpose="assist" disabled={navigation.loading} onClick={() => void navigation.retry()}>{locale === "zh-CN" ? "重试读取会话视图" : "Retry reading conversation views"}</ActionButton></div>}
    <ReadOnlyConversation session={session} locale={locale} t={t}
      delegation={session.parentSessionId ? { parentSessionId: session.parentSessionId, task: session.delegatedTask ?? null } : undefined} />
  </ChatWorkspace>;
}
