## ADDED Requirements

### Requirement: Conversation rendering follows the changed message and visible disclosure

Conversation rendering SHALL preserve the presentation and conversion of unchanged messages and Parts when another message streams or a Turn status changes. Local elapsed-time updates SHALL affect only their time display. Collapsed process and activity details SHALL defer their expensive content rendering until expanded while retaining accessible disclosure controls, original content, stable identity and the user's disclosure choice through ongoing updates.

#### Scenario: Update one message in a long history
- **WHEN** one message receives streaming content or its associated Turn changes state
- **THEN** only the affected message and changed Part presentation SHALL require new conversion; unchanged history SHALL preserve its cached conversion and rendered content
- **AND** a time tick or repeated unchanged state SHALL NOT reconvert conversation history or parse hidden tool details

#### Scenario: Expand details during and after streaming
- **WHEN** Human opens or closes an activity detail or whole-Turn process while content continues or the Turn ends
- **THEN** the control SHALL remain keyboard accessible, closed detail bodies SHALL not remain rendered, and expanded content SHALL show the latest exact Provider facts
- **AND** stable Part identity SHALL preserve the user's expansion choice; failure or interruption SHALL retain the existing process recovery and diagnostic semantics
