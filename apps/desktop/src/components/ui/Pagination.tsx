import RcPagination from "@rc-component/pagination";
import zhCN from "@rc-component/pagination/locale/zh_CN";
import enUS from "@rc-component/pagination/locale/en_US";
import { Select } from "@base-ui/react/select";
import { usePopupContainer } from "./PopupContainer";
import "./pagination.scss";

export function Pagination({ current, pageSize, total, pageSizeOptions, chinese, onChange, disabled }: {
  current: number; pageSize: number; total: number; pageSizeOptions: number[];
  chinese: boolean; onChange: (page: number, size: number) => void; disabled?: boolean;
}) {
  const popup = usePopupContainer();
  return <nav aria-label={chinese ? "分页" : "Pagination"} className="pagination">
    <RcPagination current={current} pageSize={pageSize} total={total} onChange={onChange}
      {...(disabled === undefined ? {} : { disabled })} locale={chinese ? zhCN : enUS} showSizeChanger showQuickJumper showLessItems
      pageSizeOptions={pageSizeOptions} showTotal={count => chinese ? `共 ${count} 条` : `${count} items`}
      sizeChangerRender={({ size, onSizeChange, options, disabled: sizeDisabled, "aria-label": label }) => <Select.Root value={size} onValueChange={value => { if (value !== null) onSizeChange(value); }} disabled={sizeDisabled}>
        <Select.Trigger className="pagination__size" aria-label={label}><Select.Value />{chinese ? " 条/页" : " / page"}<Select.Icon>⌄</Select.Icon></Select.Trigger>
        <Select.Portal {...popup}><Select.Positioner side="top" sideOffset={6} className="pagination__positioner"><Select.Popup className="pagination__options"><Select.List>
          {options.map(option => <Select.Item key={option.value} value={option.value} className="pagination__option"><Select.ItemText>{option.value}</Select.ItemText></Select.Item>)}
        </Select.List></Select.Popup></Select.Positioner></Select.Portal>
      </Select.Root>} />
  </nav>;
}
