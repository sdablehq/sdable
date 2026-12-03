export const requirementMarkdown = {
  content: [
    "The reader SHALL retain the source.  ",
    "This is a hard break.",
    "",
    "A separate paragraph with a [reference][source].",
    "",
    "- Parent",
    "  - Child",
    "",
    "```markdown",
    "#### Scenario: literal example",
    "",
    "    nested code",
    "```",
  ].join("\n"),
  scenarios: [
    "#### Scenario: First case\n\n- **WHEN** opened\n- **THEN** read the first result\n- **AND** keep the context",
    "#### Scenario: Second case\n\n- **WHEN** reopened\n- **THEN** read the second result\n\n[source]: https://example.com/source",
  ],
};
