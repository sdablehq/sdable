import { writeFileSync } from "node:fs";
import { evidenceLongFixture } from "../src/fixtures/evidence-long.ts";

writeFileSync(new URL("../src/fixtures/evidence-long.json", import.meta.url), `${JSON.stringify(evidenceLongFixture, null, 2)}\n`);
