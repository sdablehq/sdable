import { spawnSync } from "node:child_process";
import { nativeBuildTarget } from "./desktop-target.ts";

const target = nativeBuildTarget();
const fetch = spawnSync("cargo", ["fetch", "--locked", "--target", target.triple], { stdio: "inherit" });
if (fetch.error) throw fetch.error;
process.exitCode = fetch.status ?? 1;
