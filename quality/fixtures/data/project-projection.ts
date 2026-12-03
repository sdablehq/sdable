import type { ProjectProjection } from "../../../apps/desktop/src/types/projection.ts";

export function projectProjectionFixture(input:Pick<ProjectProjection,"projectId"> & Partial<ProjectProjection>):ProjectProjection {
 return {revision:1,changes:[],sessions:[],attemptServices:[],previewCaptures:[],matchedCount:0,totalCount:0,hasStoppableChanges:false,candidateGate:null,...input};
}
