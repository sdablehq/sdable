import { afterEach, aroundEach } from "vitest";
import { cleanup } from "vitest-browser-react/pure";
import { clearMocks } from "@tauri-apps/api/mocks";

afterEach(cleanup);

aroundEach(async (runTest) => {
  try {
    await runTest();
  } finally {
    clearMocks();
  }
});
