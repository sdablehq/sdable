import type { ComponentProps } from "react";
import { DefinitionRevisionContent } from "../definition/DefinitionRevisionContent";
import { DefinitionReferences } from "./DefinitionReferences";

type Props = Omit<ComponentProps<typeof DefinitionRevisionContent>, "referenceComparison"> & {
  projectId?: string | null | undefined;
};

export function ProjectDefinitionRevision({ projectId, ...props }: Props) {
  const { proposal, locale } = props;
  const zh = locale === "zh-CN";
  const previous = proposal?.review?.previousDocuments?.references;
  const proposed = proposal?.documents?.references;
  return <DefinitionRevisionContent {...props} referenceComparison={proposal?.documents && <>
    <DefinitionReferences project={projectId ?? ""} items={previous} zh={zh}
      label={zh ? "修订前的定稿与验收范围" : "Previous originals and requirements"} />
    <DefinitionReferences project={projectId ?? ""} items={proposed} zh={zh}
      label={zh ? "修订后的定稿与验收范围" : "Proposed originals and requirements"} />
    {Boolean(previous?.length) && !proposed?.length && <p>
      {zh ? "本次修订将移除全部定稿引用。" : "This revision removes all original references."}
    </p>}
  </>} />;
}
