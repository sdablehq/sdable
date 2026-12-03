# Scene Guides

Guide is Project-owned optional guidance, not proof of current success. Content is a title and natural Markdown body. It may describe starting conditions, steps, arrival signs and precautions. Describe approved credential access rather than storing passwords or tokens.

`GuideController` owns `guide.json`. Agent writes remain Draft; Project Human save explicitly saves and accepts. Change acceptance retains its existing recoverable finalization. The latest Accepted revision remains the default for both Human and Agent while a new Draft is reviewed separately.

Session initial context includes current accepted Guide IDs and titles. `sdable_read_context_batch` accepts `operation: guides` and 1–16 IDs, returning current records or individual errors from one scoped snapshot. Reading never records use or proves arrival. An unavailable or inapplicable guide does not block normal exploration.

The UI uses compact searchable cards. New Agent drafts receive one presentation-only highlight; pending count is derived from records and browsing is never acceptance. Empty state explains the feature; there is no description below the populated page title.

Development and tests do not imply Human Accept or a real Agent rehearsal.
