import "@desktop/styles/line-numbered-textarea.scss";
import "@desktop/styles/appearance.scss";
import "@desktop/styles/app.scss";
import { createFixture } from "./entry";
import { createRoot } from "react-dom/client";
createRoot(document.getElementById("root")!).render(createFixture());
