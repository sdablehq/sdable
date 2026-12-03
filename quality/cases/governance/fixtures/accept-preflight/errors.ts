import {fixture} from "./state";
import {reportError as reportOriginal, errorReporter, dismissError, type ErrorReportOptions} from "@desktop/lib/errorReporting";
export {errorLocale} from "@desktop/lib/errors";
export {errorReporter, dismissError};
export {reportedOperation} from "@desktop/lib/errorReporting";
export const reportError=(error:unknown, options?:ErrorReportOptions)=>{fixture.errors.push(error);return reportOriginal(error,options);};
