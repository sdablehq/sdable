import { subscribeBoardSummaries, readBoardSummaryRevisions } from "../../actions/boardSummarySubscriptions";
import { ChangeQueryRequests } from "../../actions/changeQueryRequests";
import { projectScopes, queryChanges, getChangeQueryMatches, queryChangeCounts, readChangeSummaries } from "../../lib/desktop";

export const changeQueries = new ChangeQueryRequests(queryChanges, projectId => projectScopes.scope(projectId), subscribeBoardSummaries, undefined, getChangeQueryMatches, queryChangeCounts, readChangeSummaries, readBoardSummaryRevisions);
