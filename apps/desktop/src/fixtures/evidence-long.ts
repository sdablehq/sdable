import type { ChangeProjection, ChangeReadProjection, ProjectProjection, ChangeSummaryProjection } from "../types/projection.ts";

export const evidenceLongVerification: ChangeReadProjection = {
  "attempt": {
    "id": "attempt:evidence-long",
    "projectId": "project:evidence-long",
    "changeId": "change:evidence-long",
    "targetRef": "main",
    "workspaceId": "workspace:evidence-long",
    "state": "Bound"
  },
  "recordedBasis": null,
  "candidate": null,
  "gateResult": null,
  "evidence": [
    {
      "id": "evidence:relationship-screenshot",
      "projectId": "project:evidence-long",
      "changeId": "change:evidence-long",
      "attemptId": "attempt:evidence-long",
      "observerSession": null,
      "source": "hostObservation",
      "sourceActionExecution": "action-execution:preview-capture",
      "kind": "image",
      "contentHash": "sha256:single-observation",
      "summary": null,
      "content": "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='1200' height='720'%3E%3Crect width='1200' height='720' fill='%230e1824'/%3E%3Ctext x='64' y='100' fill='%23e8f7f6' font-size='42'%3EEvidence payload stored once%3C/text%3E%3Ctext x='64' y='170' fill='%237ddbd5' font-size='26'%3EIndependent Requirement Bindings retain rationale, basis, source and admission.%3C/text%3E%3C/svg%3E"
    }
  ],
  "evidenceBindings": [
    {
      "id": "binding:view",
      "evidenceId": "evidence:relationship-screenshot",
      "requirementKey": "requirement:view",
      "applicabilityRationale": "The capture shows a single Evidence payload with the complete Binding list.",
      "limitations": [
        "Visual observation only"
      ],
      "source": "hostObservation",
      "sourceActionExecution": "action-execution:preview-capture",
      "materialBasis": "git-material:current"
    },
    {
      "id": "binding:trust",
      "evidenceId": "evidence:relationship-screenshot",
      "requirementKey": "requirement:trust",
      "applicabilityRationale": "The Requirement reference exposes the trusted current-basis Binding state.",
      "limitations": [
        "Does not prove persistence atomicity"
      ],
      "source": "humanAdmission",
      "materialBasis": "git-material:current"
    },
    {
      "id": "binding:admission",
      "evidenceId": "evidence:relationship-screenshot",
      "requirementKey": "requirement:admission",
      "applicabilityRationale": "The independent Binding remains inspectable without implying Change acceptance.",
      "limitations": [
        "Agent proposal is intentionally ineligible"
      ],
      "source": "agentReport",
      "materialBasis": "git-material:previous"
    }
  ],
  "requirementEvidence": [
    {
      "requirementKey": "requirement:view",
      "evidenceIds": [],
      "bindingIds": [],
      "status": "unverified",
      "reviewSummary": null,
      "reviewReason": null,
      "evidenceFeedback": []
    },
    {
      "requirementKey": "requirement:trust",
      "evidenceIds": [],
      "bindingIds": [],
      "status": "unverified",
      "reviewSummary": null,
      "reviewReason": null,
      "evidenceFeedback": []
    },
    {
      "requirementKey": "requirement:admission",
      "evidenceIds": [],
      "bindingIds": [],
      "status": "unverified",
      "reviewSummary": null,
      "reviewReason": null,
      "evidenceFeedback": []
    }
  ],
  "bindings": [
    {
      "bindingId": "binding:view",
      "stale": null,
      "missingRationale": false
    },
    {
      "bindingId": "binding:trust",
      "stale": null,
      "missingRationale": false
    },
    {
      "bindingId": "binding:admission",
      "stale": null,
      "missingRationale": false
    }
  ]
};

export const evidenceLongChangeProjection: ChangeProjection = {
  actionExecutions: [],
  actionApplicability: [],
  attempt: evidenceLongVerification.attempt,
  "workspacePath": "/preview/evidence-long",
  "integrity": {
    "status": "healthy"
  },
  "state": {
    "stage": "running",
    "activity": {
      "kind": "executing"
    },
    "attention": null,
    "notices": [
      "running"
    ]
  },
  "capabilities": {
    "editDraft": {
      "status": "notApplicable"
    },
    "materializeDefinition": {
      "status": "notApplicable"
    },
    "rework": {
      "status": "notApplicable"
    },
    "completeAccept": {
      "status": "notApplicable"
    },
    "beginImplementation": {
      "status": "notApplicable"
    },
    "requestReady": {
      "status": "notApplicable"
    },
    "reportBlocker": {
      "status": "notApplicable"
    },
    "approveAndRun": {
      "status": "notApplicable"
    },
    "resume": {
      "status": "notApplicable"
    },
    "stop": {
      "status": "notApplicable"
    },
    "remove": {
      "status": "notApplicable"
    },
    "delete": {
      "status": "notApplicable"
    },
    "accept": {
      "status": "notApplicable"
    },
    "recoverAccept": {
      "status": "notApplicable"
    },
    "editRuntimeSelection": {
      "status": "notApplicable"
    }
  },
  "acceptProgress": null,
  "change": {
    "id": "change:evidence-long",
    "projectId": "project:evidence-long",
    "title": "Evidence 与 Requirement 关系展示",
    "stage": "Running",
    "executionState": "active",
    "revision": 7,
    "attemptId": "attempt:evidence-long",
    "description": "One observation is stored once and audited through independent EvidenceBindings.",
    "contextChangeIds": [],
    "specKeys": [
      "trusted-evidence-candidate-gate/spec"
    ],
    "specImpacts": [
      {
        "key": "trusted-evidence-candidate-gate/spec",
        "title": "Trusted Evidence Candidate Gate",
        "kind": "modified"
      }
    ],
    "requirementKeys": [
      "requirement:view",
      "requirement:trust",
      "requirement:admission"
    ],
    "requirements": [
      {
        "id": "requirement:view",
        "changeId": "change:evidence-long",
        "kind": "openSpec",
        "spec": "trusted-evidence-candidate-gate",
        "operation": "added",
        "content": "Evidence is the primary card and its complete payload is rendered once; Requirement views reference summaries and Binding states.",
        "scenarios": [
          "One screenshot supports multiple independently auditable UI Requirements without duplicated media."
        ],
        "contentFingerprint": "requirement-content:view"
      },
      {
        "id": "requirement:trust",
        "changeId": "change:evidence-long",
        "kind": "openSpec",
        "spec": "trusted-evidence-candidate-gate",
        "operation": "modified",
        "content": "Only reasoned, trusted EvidenceBindings on the current material basis count toward completeness.",
        "scenarios": [
          "Agent-proposed or stale Bindings remain visible as specific gaps."
        ],
        "contentFingerprint": "requirement-content:trust"
      },
      {
        "id": "requirement:admission",
        "changeId": "change:evidence-long",
        "kind": "openSpec",
        "spec": "trusted-evidence-candidate-gate",
        "operation": "modified",
        "content": "Human admission belongs to each selected Binding and never implies Human Accept.",
        "scenarios": [
          "One operation creates independent admissions only for selected Requirements."
        ],
        "contentFingerprint": "requirement-content:admission"
      }
    ],
    "principleKeys": [],
    "destinationRef": "main",
    "frozenDefinition": {
      "revision": 4,
      "destinationRef": "main",
      "destinationHead": "preview-head",
      "semanticFingerprint": "sha256:preview-definition",
      "specKeys": [
        "trusted-evidence-candidate-gate/spec"
      ],
      "requirementKeys": [
        "requirement:view",
        "requirement:trust",
        "requirement:admission"
      ],
      "principleKeys": []
    },
    "candidateBasis": null,
    "openSpecChangeName": "evidence-requirement-preview",
    "workspace": {
      "id": "workspace:evidence-long",
      "state": "active",
      "baseRef": "main",
      "baseHead": "preview-head",
      "revision": 1
    },
    "definitionFingerprint": "git-material:current",
    "predecessorChangeId": null,
    "createdAtMs": null,
    "stageEnteredAtMs": null,
    "observation": null
  },
  "acceptExecution": null
};

const { attempt: _attempt, acceptProgress: _acceptProgress, acceptObservation: _acceptObservation, actionExecutions: _actionExecutions, actionApplicability: _actionApplicability, change, ...runtime } = evidenceLongChangeProjection;
const { description: _description, requirements: _requirements, specImpacts: _specImpacts, definitionDocuments: _documents, ...summary } = change;
const changeSummary: ChangeSummaryProjection = { ...runtime, change: { ...summary, hasDescription: Boolean(change.description) } };
export const evidenceLongProjectProjection: ProjectProjection = {
  projectId: change.projectId, revision: 1, matchedCount: 1, totalCount: 1,
  hasStoppableChanges: false, attemptServices: [], previewCaptures: [],
  changes: [changeSummary], sessions: [], candidateGate: null,
};

export const evidenceLongFixture = {
  "schemaVersion": 1,
  "boundary": "tauriIpc",
  "http": [],
  initialChanges: { projectId: change.projectId, items: [changeSummary] },
  "ipc": [
    {
      "command": "get_startup_diagnostics",
      "value": []
    },
    {
      "command": "get_agent_permission_attention",
      "value": []
    },
    {
      "command": "list_evidence_reviews",
      "value": {
        "revision": 1,
        "reviews": [],
        "nextCursor": null,
        "codeReview": null,
        "reviewInProgress": false
      }
    },
    {
      "command": "list_session_messages",
      "value": {
        "paused": false,
        "error": null,
        "messages": []
      }
    },
    {
      "command": "list_preview_bundles",
      "value": []
    },
    {
      "command": "get_change_history",
      "value": {
        "projectId": "project:evidence-long",
        "changeId": "change:evidence-long",
        "historyVersion": 1,
        "completeFromSequence": null,
        "hasEarlierGap": true,
        "items": [],
        "nextCursor": null,
        "currentRevision": 7,
        "currentDefinitionRevision": 4,
        "currentCandidateBasis": null
      }
    },
    {
      "command": "list_projects",
      "value": [
        {
          "id": "project:evidence-long",
          "name": "Evidence relationship audit",
          "sourcePath": "/preview/evidence-long",
          "sdablePath": "/preview/evidence-long/.sdable",
          "managementPath": "/preview/evidence-long/.sdable",
          "gitStatus": "existing",
          "available": true
        }
      ]
    },
    {
      "command": "get_setup_guide_preferences",
      "value": {
        "setupGuideCompleted": true
      }
    },
    {
      "command": "get_agent_catalog",
      "value": {
        "entries": {},
        "definitions": [],
        "configurationTests": {},
        "connectionStates": {},
        "connectionDetails": {}
      }
    },
    {
      "command": "get_agent_configuration",
      "value": {
        "runtimeSelections": {},
        "authenticationSelections": {},
        "customAgents": [],
        "preferredAgents": []
      }
    },
    {
      "command": "get_agent_intents",
      "value": {
        "configuration": {
          "schemaVersion": 1,
          "revision": 0,
          "defaultSelections": [],
          "intents": {}
        },
        "defaultStatuses": [],
        "intentStatuses": {},
        "resolutions": {},
        "triggerIntents": {},
        "retiredPromptFile": false,
        "connectionError": null
      }
    },
    {
      "command": "get_work_round_control",
      "args": { "projectId": change.projectId, "changeId": change.id },
      "value": { changeId: change.id, playing: false, updatedAtMs: 1 }
    },
    {
      "command": "get_project_service_readiness",
      "args": { "projectId": change.projectId },
      "value": []
    },
    {
      "command": "get_change_runtime_selection",
      "args": { "projectId": change.projectId, "changeId": change.id },
      "value": null
    },
    {
      "command": "get_project_session_page",
      "args": { "projectId": change.projectId, "cursor": null },
      "value": { sessions: [], nextCursor: null }
    },
    {
      "command": "get_session_rail_changes",
      "args": { "projectId": change.projectId, "cursor": null },
      "value": {
        items: [{ change: { id: change.id, title: change.title, stage: change.stage, createdAtMs: change.createdAtMs }, workRound: null }],
        sessions: [], nextCursor: null
      }
    },
    {
      "command": "read_session_realtime_snapshot",
      "args": { "projectId": change.projectId, "changeId": change.id },
      "value": { epoch: "fixture", sequence: 1, sessionId: null, changeId: change.id,
        queues: [], interactions: [], permissionAttention: [], connectionStates: {} }
    },
    {
      "command": "get_change_verification",
      "args": {
        "projectId": "project:evidence-long",
        "changeId": "change:evidence-long",
        "revision": evidenceLongChangeProjection.change.revision
      },
      "value": { projection: evidenceLongVerification, diagnostic: null }
    },
    {
      "command": "get_change_projection",
      "args": {
        "projectId": "project:evidence-long",
        "changeId": "change:evidence-long"
      },
      "value": evidenceLongChangeProjection
    },
    {
      "command": "list_action_executions",
      "args": {
        "projectId": "project:evidence-long"
      },
      "value": []
    },
    {
      "command": "inspect_project_openspec",
      "args": {
        "projectId": "project:evidence-long"
      },
      "value": {
        "specsRoot": "/preview/openspec/specs",
        "entries": []
      }
    },
    {
      "command": "list_project_principles",
      "args": {
        "projectId": "project:evidence-long"
      },
      "value": []
    },
    {
      "command": "inspect_project_git",
      "args": {
        "projectId": "project:evidence-long"
      },
      "value": ["main"]
    },
    {
      "command": "list_project_services",
      "args": {
        "projectId": "project:evidence-long"
      },
      "value": []
    },
    {
      "command": "list_attempt_services",
      "args": {
        "projectId": "project:evidence-long"
      },
      "value": []
    },
    {
      "command": "list_attempt_runtimes",
      "args": {
        "projectId": "project:evidence-long"
      },
      "value": []
    },
    {
      "command": "get_project_execution_readiness",
      "args": {
        "projectId": "project:evidence-long"
      },
      "value": {
        "eligible": false,
        "blockers": [
          "previewProfileMissing"
        ]
      }
    },
    {
      "command": "assess_project_preview_capability",
      "args": {
        "projectId": "project:evidence-long"
      },
      "value": {
        "vector": {
          "deliverySurface": "tauri",
          "dataBoundary": "tauriIpc",
          "runtimeContract": "containerizedWeb",
          "stateReachability": "seedable"
        },
        "vectorDigest": "sha256:evidence-long",
        "kind": "boundary",
        "processor": "TauriIpc",
        "reasons": [],
        "boundaryEvidence": [
          "Governed evidence-long fixture"
        ]
      }
    },
    {
      "command": "get_startup_preparation",
      "value": {
        "requestId": "fixture:preparation:application",
        "scope": "application",
        "lifecyclePhase": "Running",
        "projectId": null,
        "projectSourcePath": null,
        "projectManagementPath": null,
        "revision": 1,
        "status": "ready",
        "phase": "Open",
        "startedAtMs": 0,
        "finishedAtMs": 0,
        "error": null
      }
    },
    {
      "command": "prepare_project",
      "args": {
        "projectId": "project:evidence-long"
      },
      "value": {
        "requestId": "fixture:preparation:project:project:evidence-long",
        "scope": "project:project:evidence-long",
        "lifecyclePhase": "Active",
        "projectId": "project:evidence-long",
        "projectSourcePath": "/preview/evidence-long",
        "projectManagementPath": "/preview/evidence-long/.sdable",
        "revision": 1,
        "status": "ready",
        "phase": "Open",
        "startedAtMs": 0,
        "finishedAtMs": 0,
        "error": null
      }
    },
    {
      "command": "get_project_preparation",
      "args": {
        "projectId": "project:evidence-long"
      },
      "value": {
        "requestId": "fixture:preparation:project:project:evidence-long",
        "scope": "project:project:evidence-long",
        "lifecyclePhase": "Active",
        "projectId": "project:evidence-long",
        "projectSourcePath": "/preview/evidence-long",
        "projectManagementPath": "/preview/evidence-long/.sdable",
        "revision": 1,
        "status": "ready",
        "phase": "Open",
        "startedAtMs": 0,
        "finishedAtMs": 0,
        "error": null
      }
    }
  ]
};
