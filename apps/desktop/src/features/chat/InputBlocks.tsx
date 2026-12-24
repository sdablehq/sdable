import type { Locale } from "../../i18n/locales";
import type { InputBlock } from "../../types/structuredInput";
import { CloseIcon, EditIcon } from "../../components/ui/icons";
import "./inputBlocks.scss";

export function InputBlocks({
  blocks,
  locale,
  remove,
}: {
  blocks: InputBlock[];
  locale: Locale;
  remove?: (index: number) => void;
}) {
  const zh = locale === "zh-CN";
  return (
    <div className="chat-input-blocks" data-draft={!!remove}>
      {blocks.map(({ target, notes, mode }, index) => (
        <section key={index} className="chat-annotation" aria-label={target.title}>
          <header>
            <EditIcon size={14} aria-hidden="true" />
            <strong title={target.title}>{target.title}</strong>
            <small>
              {zh ? "工作区" : "Workspace"} · r{target.workspaceRevision}
            </small>
            {remove && (
              <button
                type="button"
                aria-label={(zh ? "移除批注引用 · " : "Remove annotation · ") + target.title}
                onClick={() => remove(index)}
              >
                <CloseIcon size={14} aria-hidden="true" />
              </button>
            )}
          </header>
          <ol>
            {notes.map((item, i) => (
              <li key={item.id}>
                <b>{i + 1}</b>
                <span>{item.text}</span>
              </li>
            ))}
          </ol>
          <details>
            <summary>
              {mode === "edit" ? (zh ? "请求修改" : "Edit request") : zh ? "引用批注" : "Quoted annotations"}
              {" · "}
              {zh ? "查看位置" : "View locations"} ({notes.length})
            </summary>
            <div className="chat-annotation__origin">
              {target.entry} · {target.experiment}
            </div>
            {notes.map(({ id, capture, screen, scene, locator }, i) => (
              <div key={id} className="chat-annotation__location">
                {capture && (
                  <svg aria-hidden="true" viewBox={`0 0 ${screen.width} ${screen.height}`}>
                    <rect
                      width={screen.width}
                      height={screen.height}
                      fill="none"
                      stroke="currentColor"
                      vectorEffect="non-scaling-stroke"
                    />
                    {capture.area.width && capture.area.height ? (
                      <rect
                        {...capture.area}
                        fill="currentColor"
                        fillOpacity=".25"
                        stroke="currentColor"
                        vectorEffect="non-scaling-stroke"
                      />
                    ) : (
                      <circle
                        cx={capture.area.x}
                        cy={capture.area.y}
                        r={Math.max(screen.width, screen.height) / 24}
                        fill="currentColor"
                      />
                    )}
                  </svg>
                )}
                <span>
                  {i + 1}. {scene}
                  {locator && <small>{locator}</small>}
                </span>
              </div>
            ))}
          </details>
        </section>
      ))}
    </div>
  );
}
