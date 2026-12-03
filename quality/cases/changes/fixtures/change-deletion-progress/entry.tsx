import type {ComponentProps} from "react";
import type {CleanupStep} from "@desktop/types/cleanup";
import {changeFixture} from "../../../../fixtures/data/domain-data";
import { useState } from 'react';
import { ChangeDeletionDialog } from '@desktop/features/projects/ChangeDeletionDialog';
import { zhCN } from '@desktop/i18n/locales/zh-CN';
declare const window: Window & {renderDeletion:(status:ComponentProps<typeof ChangeDeletionDialog>["state"]["status"],completed?:CleanupStep[])=>void};
export function DeletionFixture() {
const [{ status, completed }, setSnapshot] = useState<{ status: ComponentProps<typeof ChangeDeletionDialog>["state"]["status"]; completed: CleanupStep[] }>({ status: "confirming", completed: [] });
window.renderDeletion = (status, completed = []) => setSnapshot({ status, completed });
return (<ChangeDeletionDialog
        state={{change: changeFixture({id: 'c',projectId:'p', title: 'NAME MUST NOT APPEAR', stage: 'Draft'}), status, ...(status === 'failed' ? {error:'工作目录正在使用，请重试'} : {})}}
        progress={status === 'confirming' && completed.length === 0 ? null : {projectId: 'p', changeId: 'c', expectedRevision: 1, kind: 'delete', completed, failure: null}}
        t={zhCN} english={false} onClose={() => {}} onConfirm={() => window.renderDeletion('deleting', completed)} />);

}
