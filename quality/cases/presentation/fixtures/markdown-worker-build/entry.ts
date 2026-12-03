import { executeMarkdown } from "../../../../../apps/desktop/src/features/chat/presentation/markdownExecution";
const output = document.querySelector("output");
void executeMarkdown("**built worker** &amp; [link](https://example.com)", new AbortController().signal).then(
  tree => { if (output) { output.textContent = JSON.stringify(tree); output.dataset.state = "ready"; } },
  error => { if (output) { output.textContent = String(error); output.dataset.state = "failed"; } },
);
