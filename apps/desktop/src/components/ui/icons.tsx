import { FlowchartRegular } from "@fluentui/react-icons/headless/svg/flowchart";
import { SearchRegular } from "@fluentui/react-icons/headless/svg/search";
import { FilterRegular } from "@fluentui/react-icons/headless/svg/filter";
import { ArrowEnterLeftRegular } from "@fluentui/react-icons/headless/svg/arrow-enter-left";
import { ArrowSortRegular } from "@fluentui/react-icons/headless/svg/arrow-sort";
import { FlashRegular, FlashFilled } from "@fluentui/react-icons/headless/svg/flash";
import { TargetRegular } from "@fluentui/react-icons/headless/svg/target";
import { PlayRegular } from "@fluentui/react-icons/headless/svg/play";
import { PauseRegular } from "@fluentui/react-icons/headless/svg/pause";
import { StopFilled } from "@fluentui/react-icons/headless/svg/stop";
import { ScreenshotRegular } from "@fluentui/react-icons/headless/svg/screenshot";
import { SettingsRegular } from "@fluentui/react-icons/headless/svg/settings";
import { BranchRegular } from "@fluentui/react-icons/headless/svg/branch";
import { DocumentBulletListRegular } from "@fluentui/react-icons/headless/svg/document-bullet-list";
import { DocumentAddRegular } from "@fluentui/react-icons/headless/svg/document-add";
import { DocumentTextRegular } from "@fluentui/react-icons/headless/svg/document-text";
import { ImageRegular } from "@fluentui/react-icons/headless/svg/image";
import { BookCompassRegular } from "@fluentui/react-icons/headless/svg/book-compass";
import { DismissCircleRegular } from "@fluentui/react-icons/headless/svg/dismiss-circle";
import { BoardRegular } from "@fluentui/react-icons/headless/svg/board";
import type { FluentIcon, FluentIconsProps } from "@fluentui/react-icons/headless";
import { AddRegular } from "@fluentui/react-icons/headless/svg/add";
import { AppsRegular } from "@fluentui/react-icons/headless/svg/apps";
import { ArrowSyncRegular } from "@fluentui/react-icons/headless/svg/arrow-sync";
import { AttachRegular } from "@fluentui/react-icons/headless/svg/attach";
import { ChatAddRegular } from "@fluentui/react-icons/headless/svg/chat-add";
import { ChatSparkleRegular } from "@fluentui/react-icons/headless/svg/chat-sparkle";
import { CheckmarkRegular } from "@fluentui/react-icons/headless/svg/checkmark";
import { CheckmarkCircleRegular } from "@fluentui/react-icons/headless/svg/checkmark-circle";
import { CircleRegular } from "@fluentui/react-icons/headless/svg/circle";
import { SubtractRegular } from "@fluentui/react-icons/headless/svg/subtract";
import { InfoRegular } from "@fluentui/react-icons/headless/svg/info";
import { CircleHintRegular } from "@fluentui/react-icons/headless/svg/circle-hint";
import { ChevronDownRegular } from "@fluentui/react-icons/headless/svg/chevron-down";
import { CodeRegular } from "@fluentui/react-icons/headless/svg/code";
import { CopyRegular } from "@fluentui/react-icons/headless/svg/copy";
import { DeleteRegular } from "@fluentui/react-icons/headless/svg/delete";
import { DismissRegular } from "@fluentui/react-icons/headless/svg/dismiss";
import { EditRegular } from "@fluentui/react-icons/headless/svg/edit";
import { EyeRegular } from "@fluentui/react-icons/headless/svg/eye";
import { FolderOpenRegular } from "@fluentui/react-icons/headless/svg/folder-open";
import { GlobeRegular } from "@fluentui/react-icons/headless/svg/globe";
import { LightbulbRegular } from "@fluentui/react-icons/headless/svg/lightbulb";
import { PersonRegular } from "@fluentui/react-icons/headless/svg/person";
import { SendRegular } from "@fluentui/react-icons/headless/svg/send";
import { WarningRegular } from "@fluentui/react-icons/headless/svg/warning";
import { WindowAppsRegular } from "@fluentui/react-icons/headless/svg/window-apps";
import { WindowConsoleRegular } from "@fluentui/react-icons/headless/svg/window-console";
import { ShieldRegular } from "@fluentui/react-icons/headless/svg/shield";

type ProjectIconProps = FluentIconsProps & { size?: number };

function projectIcon(name: string, Component: FluentIcon) {
  function ProjectIcon({ size = 16, ...props }: ProjectIconProps) {
    return <Component fontSize={size} {...props} />;
  }
  ProjectIcon.displayName = name;
  return ProjectIcon;
}

export const SearchIcon = projectIcon("SearchIcon", SearchRegular);
export const AddIcon = projectIcon("AddIcon", AddRegular);
export const AppIcon = projectIcon("AppIcon", AppsRegular);
export const AppCliIcon = projectIcon("AppCliIcon", WindowAppsRegular);
export const AttachIcon = projectIcon("AttachIcon", AttachRegular);
export const CheckIcon = projectIcon("CheckIcon", CheckmarkRegular);
export const CheckCircleIcon = projectIcon("CheckCircleIcon", CheckmarkCircleRegular);
export const CircleIcon = projectIcon("CircleIcon", CircleRegular);
export const SubtractIcon = projectIcon("SubtractIcon", SubtractRegular);
export const InfoIcon = projectIcon("InfoIcon", InfoRegular);
export const CircleHintIcon = projectIcon("CircleHintIcon", CircleHintRegular);
export const ChevronDownIcon = projectIcon("ChevronDownIcon", ChevronDownRegular);
export const CopyIcon = projectIcon("CopyIcon", CopyRegular);
export const CloseIcon = projectIcon("CloseIcon", DismissRegular);
export const CodeIcon = projectIcon("CodeIcon", CodeRegular);
export const TextIcon = projectIcon("TextIcon", DocumentTextRegular);
export const ImageIcon = projectIcon("ImageIcon", ImageRegular);
export const EyeIcon = projectIcon("EyeIcon", EyeRegular);
export const CreateWithChatIcon = projectIcon("CreateWithChatIcon", ChatSparkleRegular);
export const DeleteIcon = projectIcon("DeleteIcon", DeleteRegular);
export const EditIcon = projectIcon("EditIcon", EditRegular);
export const FolderIcon = projectIcon("FolderIcon", FolderOpenRegular);
export const GlobeIcon = projectIcon("GlobeIcon", GlobeRegular);
export const LightbulbIcon = projectIcon("LightbulbIcon", LightbulbRegular);
export const PersonIcon = projectIcon("PersonIcon", PersonRegular);
export const NewSessionIcon = projectIcon("NewSessionIcon", ChatAddRegular);
export const RefreshIcon = projectIcon("RefreshIcon", ArrowSyncRegular);
export const SendIcon = projectIcon("SendIcon", SendRegular);
export const WarningIcon = projectIcon("WarningIcon", WarningRegular);
export const ShieldIcon = projectIcon("ShieldIcon", ShieldRegular);
export const CliIcon = projectIcon("CliIcon", WindowConsoleRegular);

export const BoardIcon = projectIcon("BoardIcon", BoardRegular);

export const CancelledIcon = projectIcon("CancelledIcon", DismissCircleRegular);

export const PrincipleIcon = projectIcon("PrincipleIcon", BookCompassRegular);

export const SpecIcon = projectIcon("SpecIcon", DocumentBulletListRegular);

export const DocumentAddIcon = projectIcon("DocumentAddIcon", DocumentAddRegular);

export const GuideIcon = projectIcon("GuideIcon", BranchRegular);

export const SettingsIcon = projectIcon("SettingsIcon", SettingsRegular);

export const PlayIcon = projectIcon("PlayIcon", PlayRegular);
export const PauseIcon = projectIcon("PauseIcon", PauseRegular);
export const StopFilledIcon = projectIcon("StopFilledIcon", StopFilled);
export const ScreenshotIcon = projectIcon("ScreenshotIcon", ScreenshotRegular);

export const FocusIcon = projectIcon("FocusIcon", TargetRegular);

export const FlashIcon = projectIcon("FlashIcon", FlashRegular);
export const FlashFilledIcon = projectIcon("FlashFilledIcon", FlashFilled);

export const EnterIcon = projectIcon("EnterIcon", ArrowEnterLeftRegular);

export const FilterIcon = projectIcon("FilterIcon", FilterRegular);
export const SortIcon = projectIcon("SortIcon", ArrowSortRegular);

export const FlowchartIcon = projectIcon("FlowchartIcon", FlowchartRegular);
