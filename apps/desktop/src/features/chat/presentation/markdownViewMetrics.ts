const emptyMetrics = () => ({
  materialized: 0,
  textCharacters: 0,
  parseCalls: 0,
  parsedCharacters: 0,
  fullParses: 0,
  tailParses: 0,
});
export const markdownViewMetrics = emptyMetrics();
export function resetMarkdownViewMetrics() {
  Object.assign(markdownViewMetrics, emptyMetrics());
}
