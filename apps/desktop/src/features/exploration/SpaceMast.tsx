import { Concept } from "../../components/ui/Concept";
import { WorkLinks } from "./WorkLinks";
import {
  ArchiveIcon,
  ArrowLeftIcon,
  ChevronDownIcon,
  FlagIcon,
  PersonIcon,
  StarIcon,
  StarFilledIcon,
} from "../../components/ui/icons";
import type { Space, Update } from "./data";
import "./spaceMast.scss";

type Props = {
  space: Space;
  zh: boolean;
  owner: string;
  busy: boolean;
  goBack: () => void;
  assigning: boolean;
  toggleOwner?: (() => void) | undefined;
  mark: (changes: Pick<Extract<Update, { kind: "mark" }>, "waiting" | "pinned" | "archived">) => void;
};

export function SpaceMast({ space, owner, busy, goBack, mark, assigning, toggleOwner, zh }: Props) {
  const follow = space.pinned ? (zh ? "已关注" : "Following") : zh ? "关注" : "Follow";
  const waiting = zh ? "待决定" : "Needs you";
  const archive = space.archived ? (zh ? "恢复" : "Restore") : zh ? "归档" : "Archive";
  const assign = zh ? "交给已有合作者" : "Assign a collaborator";
  const profile = (
    <>
      <PersonIcon aria-hidden="true" />
      <b>{owner}</b>
    </>
  );
  return (
    <header className="space-mast workspace-page-header" data-tauri-drag-region data-running={space.running} data-archived={space.archived}>
      <div className="space-mast__actions" data-tauri-drag-region>
        <button
          type="button"
          aria-label={zh ? "返回空间总览" : "Back to spaces"}
          title={zh ? "返回空间总览" : "Back to spaces"}
          onClick={goBack}
        >
          <ArrowLeftIcon />
        </button>
        <h1 data-tauri-drag-region title={space.title}>
          <Concept display="icon" kind="space" /> {space.title}
        </h1>
        {toggleOwner ? (
          <button
            type="button"
            className="space-mast__owner"
            aria-expanded={assigning}
            title={assign}
            aria-label={owner + " · " + assign}
            onClick={toggleOwner}
          >
            {profile}
            <ChevronDownIcon />
          </button>
        ) : (
          <div className="space-mast__owner">{profile}</div>
        )}
        <WorkLinks kind="space" id={space.id} />
        {!space.archived && (
          <>
            <button
              type="button"
              title={follow}
              aria-label={follow}
              aria-pressed={space.pinned}
              disabled={busy}
              onClick={() => mark({ pinned: !space.pinned })}
            >
              {space.pinned ? <StarFilledIcon /> : <StarIcon />}
            </button>
            <button
              type="button"
              className="space-mast__wait"
              title={waiting}
              aria-label={waiting}
              aria-pressed={space.waiting}
              disabled={busy}
              onClick={() => mark({ waiting: !space.waiting })}
            >
              <FlagIcon />
              {space.waiting && <span>{waiting}</span>}
            </button>
          </>
        )}
        <button
          type="button"
          title={archive}
          aria-label={archive}
          disabled={busy || space.running}
          onClick={() => mark({ archived: !space.archived })}
        >
          {space.archived ? archive : <ArchiveIcon />}
        </button>
      </div>
    </header>
  );
}
