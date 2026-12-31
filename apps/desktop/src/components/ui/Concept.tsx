import { useLocale } from "../../i18n";
import { locales, type Locale, type Translation } from "../../i18n/locales";
import {
  BeakerIcon, BranchRequestIcon, CompassNorthwestIcon, ConversationIcon, DocumentCheckmarkIcon,
  FlagIcon, LayerDiagonalIcon, LightbulbIcon, TopicIcon,
} from "./icons";
import "./concept.scss";

function HomeIcon({ size, ...props }: { size: number; className: string }) {
  return (
    <svg {...props} width={size} height={size} viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.5">
      <path d="M2.5 9 10 2.5 17.5 9v8H12v-5H8v5H2.5Z" strokeLinejoin="round" />
    </svg>
  );
}

// Delivery and an individual Change share a visual identity across all surfaces.
const change = { Icon: BranchRequestIcon, label: "conceptChange", plural: "changes" } as const;
const concepts = {
  home: { Icon: HomeIcon, label: "conceptHome" },
  change,
  delivery: { Icon: change.Icon, label: "navDeliver" },
  space: { Icon: LayerDiagonalIcon, label: "conceptSpace", plural: "navSpaces" },
  artifact: { Icon: DocumentCheckmarkIcon, label: "conceptArtifact", plural: "navArtifacts" },
  experiment: { Icon: BeakerIcon, label: "conceptExperiment" },
  conversation: { Icon: ConversationIcon, label: "conceptConversation" },
  exploration: { Icon: CompassNorthwestIcon, label: "navExplore" },
  initiative: { Icon: FlagIcon, label: "conceptInitiative" },
  point: { Icon: LightbulbIcon, label: "conceptPoint", plural: "conceptPoints" },
  topic: { Icon: TopicIcon, label: "conceptTopic" },
} as const;

export type ConceptKind = keyof typeof concepts;

export function conceptLabel(kind: ConceptKind, language: Translation | Locale, plural = false) {
  const t = typeof language === "string" ? locales[language] : language;
  const entry = concepts[kind];
  return t[plural && "plural" in entry ? entry.plural : entry.label];
}

type Props = {
  kind: ConceptKind;
  display?: "icon" | "text" | "both";
  size?: number;
  plural?: boolean;
  t?: Translation;
  locale?: Locale;
};

function LocalLabel({ kind, plural }: Pick<Props, "kind" | "plural">) {
  const { t } = useLocale();
  return conceptLabel(kind, t, plural);
}

export function Concept({ kind, display = "both", size = 15, plural = false, t, locale }: Props) {
  const { Icon } = concepts[kind];
  const language = locale ?? t;
  return (
    <>
      {display !== "text" && (
        <Icon className="work-object-icon" data-concept={kind} size={size} aria-hidden="true" />
      )}
      {display !== "icon" && (
        <span>{language ? conceptLabel(kind, language, plural) : <LocalLabel kind={kind} plural={plural} />}</span>
      )}
    </>
  );
}
