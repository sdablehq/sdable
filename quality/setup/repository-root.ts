import { inject } from "vitest";

declare module "vitest" { interface ProvidedContext { repositoryRoot: string } }

process.chdir(inject("repositoryRoot"));
