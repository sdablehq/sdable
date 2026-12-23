import { usePopupContainer } from "../ui/PopupContainer";
import { Popover } from "@base-ui/react/popover";
import { Command } from "cmdk";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ComponentPropsWithoutRef,
  type ReactNode,
} from "react";
import { CheckIcon, ChevronDownIcon } from "../ui/icons";

export type ModelSelectorOption = {
  id: string;
  name: string;
  description?: string;
  icon?: ReactNode;
  disabled?: boolean;
  keywords?: readonly string[];
};

type ModelSelectorContextValue = {
  models: readonly ModelSelectorOption[];
  value: string | undefined;
  selectedModel: ModelSelectorOption | undefined;
  setValue: (value: string) => void;
  setOpen: (open: boolean) => void;
};

const ModelSelectorContext = createContext<ModelSelectorContextValue | null>(null);

function useModelSelectorContext() {
  const context = useContext(ModelSelectorContext);
  if (!context) throw new Error("ModelSelector parts must be used within ModelSelector.Root");
  return context;
}

function useControllableState<T>({
  value,
  defaultValue,
  onChange,
}: {
  value: T | undefined;
  defaultValue: T | undefined;
  onChange: ((next: T) => void) | undefined;
}) {
  const [internalValue, setInternalValue] = useState(defaultValue);
  const controlled = value !== undefined;
  const currentValue = controlled ? value : internalValue;
  const onChangeRef = useRef(onChange);
  useEffect(() => { onChangeRef.current = onChange; });
  const setValue = useCallback((next: T) => {
    if (!controlled) setInternalValue(next);
    onChangeRef.current?.(next);
  }, [controlled]);
  return [currentValue, setValue] as const;
}

type ModelSelectorRootProps = {
  models: readonly ModelSelectorOption[];
  value?: string;
  defaultValue?: string;
  onValueChange?: (value: string) => void;
  open?: boolean;
  defaultOpen?: boolean;
  onOpenChange?: (open: boolean) => void;
  children: ReactNode;
};

function ModelSelectorRoot({ models, value: valueProp, defaultValue, onValueChange, open: openProp, defaultOpen, onOpenChange, children }: ModelSelectorRootProps) {
  const [value, setValue] = useControllableState({
    value: valueProp,
    defaultValue: defaultValue ?? models[0]?.id,
    onChange: onValueChange,
  });
  const [open, setOpen] = useControllableState({
    value: openProp,
    defaultValue: defaultOpen ?? false,
    onChange: onOpenChange,
  });
  const selectedModel = models.find((model) => model.id === value);
  const contextValue = useMemo(() => ({ models, value, selectedModel, setValue, setOpen }), [models, value, selectedModel, setValue, setOpen]);

  return <ModelSelectorContext.Provider value={contextValue}>
    <Popover.Root open={open ?? false} onOpenChange={setOpen}>{children}</Popover.Root>
  </ModelSelectorContext.Provider>;
}

type ModelSelectorTriggerProps = ComponentPropsWithoutRef<typeof Popover.Trigger>;

function ModelSelectorTrigger({ className = "", children, onKeyDown, ...props }: ModelSelectorTriggerProps) {
  const { setOpen } = useModelSelectorContext();
  return <Popover.Trigger
    type="button"
    role="combobox"
    aria-haspopup="listbox"
    className={`model-selector__trigger ${className}`.trim()}
    onKeyDown={(event) => {
      onKeyDown?.(event);
      if (event.defaultPrevented) return;
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        setOpen(true);
      }
    }}
    {...props}
  >
    {children ?? <ModelSelectorValue />}
    <ChevronDownIcon size={13} aria-hidden="true" />
  </Popover.Trigger>;
}

type ModelSelectorValueProps = {
  placeholder?: ReactNode;
  className?: string;
};

function ModelSelectorValue({ placeholder = "Select", className = "" }: ModelSelectorValueProps) {
  const { selectedModel } = useModelSelectorContext();
  if (!selectedModel) return <span className={`model-selector__placeholder ${className}`.trim()}>{placeholder}</span>;
  return <span className={`model-selector__value ${className}`.trim()}>
    {selectedModel.icon && <span className="model-selector__icon">{selectedModel.icon}</span>}
    <span className="model-selector__name">{selectedModel.name}</span>
  </span>;
}

type ModelSelectorContentProps = Omit<ComponentPropsWithoutRef<typeof Popover.Popup>, "children"> & {
  label: string;
  side?: ComponentPropsWithoutRef<typeof Popover.Positioner>["side"];
  align?: ComponentPropsWithoutRef<typeof Popover.Positioner>["align"];
  sideOffset?: number;
  children?: ReactNode;
};

function ModelSelectorContent({ label, side = "top", align = "start", sideOffset = 6, className = "", children, ...props }: ModelSelectorContentProps) {
  const { value } = useModelSelectorContext();
  const inputRef = useRef<HTMLInputElement>(null);
  const popup = usePopupContainer();
  return <Popover.Portal {...popup}>
    <Popover.Positioner className="model-selector__positioner" side={side} align={align} sideOffset={sideOffset}>
      <Popover.Popup
        className={`model-selector__content ${className}`.trim()}
        initialFocus={inputRef}
        {...props}
      >
        <Command className="model-selector__command" {...(value === undefined ? {} : { defaultValue: value })} loop label={label}>
          <Command.Input ref={inputRef} className="model-selector__focus-anchor" aria-label={label} readOnly />
          {children ?? <ModelSelectorList label={label} />}
        </Command>
      </Popover.Popup>
    </Popover.Positioner>
  </Popover.Portal>;
}

type ModelSelectorListProps = ComponentPropsWithoutRef<typeof Command.List>;

function ModelSelectorList({ children, ...props }: ModelSelectorListProps) {
  const { models } = useModelSelectorContext();
  return <Command.List className="model-selector__list" {...props}>
    {children ?? <Command.Group>{models.map((model) => <ModelSelectorItem key={model.id} model={model} />)}</Command.Group>}
  </Command.List>;
}

type ModelSelectorItemProps = Omit<ComponentPropsWithoutRef<typeof Command.Item>, "value" | "onSelect"> & {
  model: ModelSelectorOption;
  onSelect?: (value: string) => void;
};

function ModelSelectorItem({ model, className = "", children, onSelect, ...props }: ModelSelectorItemProps) {
  const { value, setValue, setOpen } = useModelSelectorContext();
  const selected = value === model.id;
  return <Command.Item
    value={model.id}
    keywords={[model.name, ...(model.keywords ?? [])]}
    {...(model.disabled === undefined ? {} : { disabled: model.disabled })}
    aria-selected={selected}
    className={`model-selector__item ${selected ? "is-selected" : ""} ${className}`.trim()}
    onSelect={(selectedValue) => {
      setValue(model.id);
      setOpen(false);
      onSelect?.(selectedValue);
    }}
    {...props}
  >
    {children ?? <>
      {model.icon && <span className="model-selector__icon">{model.icon}</span>}
      <span className="model-selector__item-copy">
        <span className="model-selector__name">{model.name}</span>
        {model.description && <span className="model-selector__description">{model.description}</span>}
      </span>
    </>}
    {selected && <CheckIcon className="model-selector__check" size={14} aria-hidden="true" />}
  </Command.Item>;
}

export const ModelSelector = {
  Root: ModelSelectorRoot,
  Trigger: ModelSelectorTrigger,
  Value: ModelSelectorValue,
  Content: ModelSelectorContent,
  List: ModelSelectorList,
  Item: ModelSelectorItem,
};
