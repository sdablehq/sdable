import { resolve } from "node:path";
import type { ResolvedConfig } from "vite";
import react from "@vitejs/plugin-react";
import { playwright } from "@vitest/browser-playwright";
import { configDefaults, defineConfig } from "vitest/config";

import { repositoryRoot } from "./config/test-paths.ts";
import { deferredVitestFiles, deferredBrowserFiles, nativePermissionsTest, nativeSequenceTests } from "./deferred/service-preview.ts";

const browserProvider = playwright({ contextOptions: { locale: "zh-CN", permissions: ["clipboard-read", "clipboard-write"] } });
delete browserProvider.prewarm;

const excludes = (prefix = "") => [
  ...configDefaults.exclude,
  ...deferredVitestFiles
    .filter(file => file.startsWith(prefix))
    // Desktop contracts exercise permissions separately from the first-release catalog.
    .filter(file => file !== nativePermissionsTest || process.env.SDABLE_TEST_NATIVE_PERMISSIONS !== "1")
    // Only the opt-in Host sequence supplies the managed CUA socket and driver identity.
    .filter(file => !nativeSequenceTests.includes(file) || process.env.SDABLE_NATIVE_SEQUENCE_TEST !== "1")
    .map(file => file.slice(prefix.length)),
];

export default defineConfig({
  root: repositoryRoot,
  test: {
    passWithNoTests: false,
    retry: 0,
    repeats: 0,
    attachmentsDir: resolve(process.env.SDABLE_TEST_RESOURCE_DIR ?? resolve(repositoryRoot, ".test-results"), "vitest-attachments"),
    projects: [
      {
        plugins: [react()],
        test: {
          name: "quality",
          environment: "node",
          include: ["quality/**/*.vitest.test.{ts,mjs}"],
          exclude: [...excludes(), "quality/cases/**/*.page.vitest.test.ts", "quality/cases/**/*.app.vitest.test.ts", "quality/cases/contracts/openspec-bundle.vitest.test.ts", "quality/cases/runtime/packaged-*.vitest.test.ts"],
          provide: { repositoryRoot },
          setupFiles: [resolve(repositoryRoot, "quality/setup/repository-root.ts")],
        },
      },
      {
        test: {
          name: "quality-preview-protocol",
          environment: "node",
          include: [
            "quality/cases/runtime/packaged-*.vitest.test.ts",
            "quality/cases/scripts/preview-release-packaging.vitest.test.ts",
            "tooling/build/src/prepare-local-preview-delivery.vitest.test.ts",
          ],
          hookTimeout: 120_000,
          provide: { repositoryRoot },
          setupFiles: [resolve(repositoryRoot, "quality/setup/repository-root.ts")],
        },
      },
      {
        test: {
          name: "quality-openspec",
          environment: "node",
          globalSetup: [resolve(repositoryRoot, "quality/setup/openspec-material.ts")],
          include: ["quality/cases/contracts/openspec-bundle.vitest.test.ts"],
        },
      },
      ...[false, true].map((application) => ({
        plugins: [
          {
            name: "node-page-driver-conditions",
            configResolved(config: ResolvedConfig) {
              config.ssr.resolve = {
                ...config.ssr.resolve,
                conditions: ["node"],
              };
            },
          },
        ],
        test: {
          name: application ? "quality-ui-app" : "quality-ui",
          fileParallelism: false,
          environment: "node" as const,
          globalSetup: [
            resolve(repositoryRoot, "quality/setup/ui-setup.ts"),
            ...(application
              ? [resolve(repositoryRoot, "quality/setup/ui-app-setup.ts")]
              : []),
          ],
          setupFiles: [
            resolve(repositoryRoot, "quality/setup/repository-root.ts"),
          ],
          provide: { repositoryRoot },
          include: application
            ? ["quality/cases/**/*.app.vitest.test.ts"]
            : [
                "quality/cases/**/*.page.vitest.test.ts",
              ],
          exclude: [
            ...excludes(),
            ...deferredBrowserFiles,
            ...(application ? [] : ["**/*.app.vitest.test.ts"]),
          ],
          testTimeout: 60_000,
          hookTimeout: 120_000,
        },
      })),
      {
        root: resolve(repositoryRoot, "apps/desktop"),
        optimizeDeps: {
          include: [
            "layer-diagonal", "compass-northwest", "beaker", "compose", "document-checkmark", "connected",
            "mic", "star", "archive", "flag", "shield", "open", "more-horizontal", "full-screen-maximize", "full-screen-minimize", "panel-left",
            "arrow-expand", "arrow-swap", "arrow-up", "box", "chat-add", "chat", "panel-right", "picture-in-picture", "re-order-dots-vertical",
          ].map(
            icon => "@fluentui/react-icons/headless/svg/" + icon,
          ),
        },
        resolve: { conditions: ["worker", "module", "browser", "development|production"], dedupe: ["react", "react-dom"] },
        plugins: [react()],
        test: {
          name: "apps/desktop-browser",
          globalSetup: [resolve(repositoryRoot, "quality/setup/browser-material.ts")],
          include: ["src/**/*.browser.vitest.test.tsx"],
          exclude: excludes("apps/desktop/"),
          testTimeout: 15_000,
          browser: {
            enabled: true,
            headless: true,
            provider: browserProvider,
            instances: [{ browser: "chromium" }],
          },
        },
      },
      {
        root: resolve(repositoryRoot, "quality"),
        optimizeDeps: {
          entries: [
            resolve(repositoryRoot, "apps/desktop/src/components/ui/icons.tsx"),
            resolve(repositoryRoot, "apps/desktop/src/features/chat/presentation/markdown.worker.ts"),
          ],
          include: ["@jsonforms/core", "@tauri-apps/api/app", "@tauri-apps/plugin-dialog", "ajv"],
        },
        resolve: { conditions: ["worker", "module", "browser", "development|production"], dedupe: ["react", "react-dom"], alias: { "@desktop": resolve(repositoryRoot, "apps/desktop/src") } },
        plugins: [react()],
        test: {
          name: "quality-browser",
          setupFiles: [
            resolve(repositoryRoot, "quality/setup/browser-selectors.ts"),
            resolve(repositoryRoot, "quality/setup/browser-cleanup.ts"),
          ],
          globalSetup: [resolve(repositoryRoot, "quality/setup/browser-material.ts")],
          include: ["cases/**/*.browser.vitest.test.tsx"],
          exclude: excludes("quality/"),
          testTimeout: 30_000,
          browser: {
            enabled: true,
            headless: true,
            provider: browserProvider,
            instances: [{ browser: "chromium", viewport: { width: 800, height: 600 } }],
          },
        },
      },
      ...["apps/desktop", "previews/web", "previews/tauri", "tooling/build", "packages/service-runtime", "packages/node-operations", "third-party/tilt"].map(owner => ({
        plugins: [],
        test: {
          name: owner,
          provide: { repositoryRoot },
          setupFiles: [resolve(repositoryRoot, "quality/setup/repository-root.ts")],
          environment: "node" as const,
          include: [`${owner}/**/*.vitest.test.ts`],
          exclude: excludes(),
        },
      })),
    ],
  },
});
