import { useState } from "react";
import { IconButton } from "../../components/ui/IconButton";
import { RefreshIcon } from "../../components/ui/icons";
import type { Translation } from "../../i18n/locales";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { VoiceModelRow } from "./VoiceSettingsPanel";
import { SharedComponentPanel } from "./SharedComponentPanel";
import { SettingsGroup } from "./SettingsGroup";
import { refreshTilt, TiltComponentPanel } from "./TiltComponentPanel";

export function BaseComponentsPanel({ t, active }: { t: Translation; active: boolean }) {
  const [revision, refresh] = useState(0);
  const busy = useApplicationStore(state => state.tilt.busy);
  return <SettingsGroup title={t.baseComponentsTitle} headingAction={
    <IconButton purpose="assist" label={t.refreshRuntime} disabled={busy !== null}
      onClick={() => { refresh(value => value + 1); void refreshTilt(true); }}>
      <RefreshIcon aria-hidden="true" />
    </IconButton>}>
    <TiltComponentPanel t={t} active={active} />
    <SharedComponentPanel id="cua" t={t} active={active} revision={revision} />
    <SharedComponentPanel id="kata" t={t} active={active} revision={revision} />
    {active && <VoiceModelRow t={t} revision={revision} />}
  </SettingsGroup>;
}
