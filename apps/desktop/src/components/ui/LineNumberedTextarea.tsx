import { useMemo, useRef, type TextareaHTMLAttributes, type UIEvent } from "react";

type LineNumberedTextareaProps = Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, "onChange" | "value"> & {
  value: string;
  onChange: (value: string) => void;
};

export function LineNumberedTextarea({ value, onChange, onScroll, ...props }: LineNumberedTextareaProps) {
  const gutterRef = useRef<HTMLDivElement>(null);
  const lineNumbers = useMemo(() => value.split(/\r?\n/).map((_, index) => <span key={index}>{index + 1}</span>), [value]);

  function handleScroll(event: UIEvent<HTMLTextAreaElement>) {
    if (gutterRef.current) gutterRef.current.scrollTop = event.currentTarget.scrollTop;
    onScroll?.(event);
  }

  return <div className="line-numbered-textarea">
    <div ref={gutterRef} className="line-numbered-textarea__gutter" aria-hidden="true"><div>{lineNumbers}</div></div>
    <textarea {...props} wrap={props.wrap ?? "off"} value={value} onChange={(event) => onChange(event.target.value)} onScroll={handleScroll} />
  </div>;
}
