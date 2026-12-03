import babelParser from "@babel/eslint-parser";
import { defineConfig } from "eslint/config";

export default defineConfig([{
  files: ["cases/**/*.browser.vitest.test.tsx"],
  languageOptions: {
    parser: babelParser,
    parserOptions: {
      requireConfigFile: false,
      babelOptions: {
        babelrc: false,
        configFile: false,
        parserOpts: { plugins: ["typescript", "jsx"] },
      },
    },
  },
  rules: {
    "no-restricted-imports": ["error", {
      paths: [
        { name: "react-dom", importNames: ["render", "hydrate", "unmountComponentAtNode", "default"], message: "Use the Browser Mode renderer and its render result." },
        { name: "react-dom/client", importNames: ["createRoot", "hydrateRoot", "default"], message: "Mount with vitest-browser-react." },
        { name: "vitest-browser-react", message: "Import from vitest-browser-react/pure. The project setup already owns cleanup." },
        { name: "vitest-browser-react/pure", importNames: ["cleanup"], message: "Use the render result to unmount a specific component." },
        { name: "@tauri-apps/api/mocks", importNames: ["clearMocks"], message: "The project setup releases Tauri mocks after component teardown." },
      ],
    }],
  },
}]);
