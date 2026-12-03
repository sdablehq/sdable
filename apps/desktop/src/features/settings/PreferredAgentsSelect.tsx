import { Menu } from "@base-ui/react/menu";
import { AgentIcon } from "../../components/agent/AgentIcon";
import { CheckIcon, ChevronDownIcon } from "../../components/ui/icons";

export function PreferredAgentsSelect({ label, summary, options, onChange }: {
  label: string; summary: string; options: { id: string; label: string; checked: boolean; disabled: boolean }[];
  onChange: (id: string, checked: boolean) => void;
}) {
  return <Menu.Root modal={false}>
    <Menu.Trigger className="settings-select" aria-label={label}><span>{summary}</span><ChevronDownIcon size={14} aria-hidden="true" /></Menu.Trigger>
    <Menu.Portal><Menu.Positioner className="settings-menu-positioner" side="bottom" align="end" sideOffset={5}>
      <Menu.Popup className="settings-multiselect" aria-label={label}>
        {options.map(option => <Menu.CheckboxItem key={option.id} className="settings-multiselect__option" label={option.label} checked={option.checked} disabled={option.disabled} closeOnClick={false} onCheckedChange={checked => onChange(option.id, checked)}>
          <AgentIcon agent={option.id} /><span>{option.label}</span><Menu.CheckboxItemIndicator><CheckIcon size={15} aria-hidden="true" /></Menu.CheckboxItemIndicator>
        </Menu.CheckboxItem>)}
      </Menu.Popup>
    </Menu.Positioner></Menu.Portal>
  </Menu.Root>;
}
