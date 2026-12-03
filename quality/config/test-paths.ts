import { fileURLToPath } from "node:url";
import { resolve } from "node:path";

export const repositoryRoot = resolve(fileURLToPath(new URL("../../", import.meta.url)));
export const desktopRoot = resolve(repositoryRoot, "apps/desktop");
export const repositoryPath = (...parts: string[]) => resolve(repositoryRoot, ...parts);
export const desktopSourcePath = (...parts: string[]) => resolve(desktopRoot, "src", ...parts);
