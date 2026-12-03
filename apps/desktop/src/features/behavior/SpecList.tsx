import { useEffect, useId, useMemo, useState, type ReactNode } from "react";
import { DisclosureChevron } from "../../components/ui/Disclosure";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { LoadingState } from "../../components/ui/LoadingState";
import { MarkdownView } from "../../components/ui/MarkdownView";
import type { Translation } from "../../i18n/locales";
import { projectSpecTitleForDisplay } from "../../lib/openSpecPresentation";
import type { OpenSpecDocumentRead, OpenSpecSpecEntry } from "../../types/semantics";


type SpecListProps = {
  specs: OpenSpecSpecEntry[];
  documents: Record<string, OpenSpecDocumentRead>;
  onReadDocument: (key: string) => void;
  onRetryDocument: (key: string) => void;
  onProposeChange: (title: string, specKeys?: string[], principleKeys?: string[]) => void;
  t: Translation;
};

type DirectoryNode = {
  name: string;
  capability: string;
  spec?: OpenSpecSpecEntry;
  children: Map<string, DirectoryNode>;
};

function specDirectory(specs: OpenSpecSpecEntry[]) {
  const root = new Map<string, DirectoryNode>();
  for (const spec of specs) {
    const capability = spec.key.replace(/\/spec$/, "");
    const segments = capability.split("/");
    let children = root;
    let path = "";
    for (const segment of segments) {
      path = path ? `${path}/${segment}` : segment;
      let node = children.get(segment);
      if (!node) {
        node = { name: segment, capability: path, children: new Map() };
        children.set(segment, node);
      }
      if (path === capability) node.spec = spec;
      children = node.children;
    }
  }
  return root;
}

export function SpecList({ specs, documents, onReadDocument, onRetryDocument, onProposeChange, t }: SpecListProps) {
  const tree = useMemo(() => specDirectory(specs), [specs]);
  return <div className="behavior-list spec-list">
    {tree.size === 0
      ? <div className="board-behavior__empty behavior-list__empty"><h2>{t.specsEmptyTitle}</h2></div>
      : <ol className="spec-list__items">{Array.from(tree.values(), node =>
        <SpecNode key={node.capability} node={node} documents={documents} onReadDocument={onReadDocument}
          onRetryDocument={onRetryDocument} onProposeChange={onProposeChange} t={t} />)}</ol>}
  </div>;
}

type ReaderActions = Pick<SpecListProps, "documents" | "onReadDocument" | "onRetryDocument" | "onProposeChange" | "t">;

function SpecNode({ node, documents, onReadDocument, onRetryDocument, onProposeChange, t }: ReaderActions & { node: DirectoryNode }) {
  const [open, setOpen] = useState(false);
  const childrenId = useId();
  const directoryToggle = node.children.size > 0 && <button type="button"
    className="spec-directory__toggle" aria-expanded={open} aria-controls={childrenId}
    aria-label={t.specSubdirectory(node.capability)} onClick={() => setOpen(current => !current)}>
    <span className="spec-directory__sign" aria-hidden="true">{open ? "−" : "+"}</span>
    {!node.spec && <span>{node.name}</span>}
  </button>;
  return <li>
    {node.spec
      ? <SpecCard spec={node.spec} directoryToggle={directoryToggle} documents={documents}
        onReadDocument={onReadDocument} onRetryDocument={onRetryDocument}
        onProposeChange={onProposeChange} t={t} />
      : directoryToggle}
    {open && node.children.size > 0 && <ol className="spec-list__items spec-directory__children" id={childrenId}>
      {Array.from(node.children.values(), child =>
        <SpecNode key={child.capability} node={child} documents={documents} onReadDocument={onReadDocument}
          onRetryDocument={onRetryDocument} onProposeChange={onProposeChange} t={t} />)}
    </ol>}
  </li>;
}

function SpecCard({ spec, directoryToggle, documents, onReadDocument, onRetryDocument, onProposeChange, t }: ReaderActions & {
  spec: OpenSpecSpecEntry; directoryToggle: ReactNode;
}) {
  const [specExpanded, setSpecExpanded] = useState(false);
  const specPanelId = useId();
  const specTitle = projectSpecTitleForDisplay(spec.title);
  const read = documents[spec.key];
  const [expandedRequirements, setExpandedRequirements] = useState<Set<string>>(() => new Set());
  const [expandedScenarios, setExpandedScenarios] = useState<Set<string>>(() => new Set());

  useEffect(() => {
    if (specExpanded) onReadDocument(spec.key);
  }, [specExpanded, spec.key, onReadDocument]);

  function toggle(current: Set<string>, key: string, update: (next: Set<string>) => void) {
    const next = new Set(current);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    update(next);
  }

  return <article data-session-drop-behavior-kind="spec" data-session-drop-behavior-key={spec.key} className={`spec-card${specExpanded ? " spec-card--expanded" : ""}`}>
    <header className="spec-card__header">
      {directoryToggle}
      <button className="spec-card__toggle" type="button" aria-expanded={specExpanded} aria-controls={specPanelId} onClick={() => setSpecExpanded(value => !value)}>
        <span className="spec-card__identity"><strong>{specTitle}</strong><code>{spec.key}</code></span>
      </button>
      <ActionButton className="spec-card__edit" purpose="assist" onClick={() => onProposeChange(`${t.proposeEdit}: ${specTitle}`, [spec.key], [])}>{t.proposeEdit}</ActionButton>
    </header>

    {specExpanded && <div className="spec-card__body" id={specPanelId}>
      {read?.error != null
        ? <div className="spec-card__read-error">
          <ErrorProjection error={read.error} fallback={t.unknownError} title={t.errorTitle} />
          <ActionButton purpose="assist" onClick={() => onRetryDocument(spec.key)} disabled={read.loading}>{t.retry}</ActionButton>
        </div>
        : read?.value == null
          ? <LoadingState label={t.loading} inline />
          : read.value.requirements.length > 0
            ? <ol className="spec-card__requirements">{read.value.requirements.map((requirement, requirementIndex) => {
              const requirementKey = `${spec.key}:requirement:${requirementIndex}`;
              const requirementExpanded = expandedRequirements.has(requirementKey);
              const requirementPanelId = `${specPanelId}-requirement-${requirementIndex}`;
              return <li key={requirementKey}>
                <button className="spec-requirement__toggle" type="button" aria-expanded={requirementExpanded} aria-controls={requirementPanelId} onClick={() => toggle(expandedRequirements, requirementKey, setExpandedRequirements)}>
                  <strong>{requirement.title}</strong>
                  <small>{t.scenarioCount(requirement.scenarios.length)}</small>
                  <DisclosureChevron size={12} />
                </button>
                {requirementExpanded && <div className="spec-requirement__body" id={requirementPanelId}>
                  {requirement.content && <MarkdownView preserveSource className="spec-markdown spec-requirement__content" content={requirement.content} />}
                  {requirement.scenarios.length > 0 && <ol className="spec-scenario-list">{requirement.scenarios.map((scenario, scenarioIndex) => {
                    const scenarioKey = `${requirementKey}:scenario:${scenarioIndex}`;
                    const scenarioExpanded = expandedScenarios.has(scenarioKey);
                    const scenarioPanelId = `${requirementPanelId}-scenario-${scenarioIndex}`;
                    return <li key={scenarioKey}>
                      <button className="spec-scenario__toggle" type="button" aria-expanded={scenarioExpanded} aria-controls={scenarioPanelId} onClick={() => toggle(expandedScenarios, scenarioKey, setExpandedScenarios)}>
                        <span>{scenario.title}</span>
                        <DisclosureChevron size={10} />
                      </button>
                      {scenarioExpanded && <div id={scenarioPanelId}><MarkdownView preserveSource className="spec-markdown spec-scenario__content" content={scenario.content} /></div>}
                    </li>;
                  })}</ol>}
                </div>}
              </li>;
            })}</ol>
            : <div className="spec-card__empty-requirements">{t.emptyRequirements}</div>}
      <footer className="spec-card__footer"><code title={spec.path}>{spec.path}</code></footer>
    </div>}
  </article>;
}
