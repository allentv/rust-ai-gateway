## Purpose

Enhance the chat interface with system prompt configuration, model parameters, response metadata, markdown rendering, and conversation management to provide a complete demo experience. The UI is built with TypeScript + Vite + Preact, using pnpm as the package manager.

## ADDED Requirements

### Requirement: System prompt configuration
- The chat interface MUST include a system prompt textarea above the message input.
- The system prompt MUST be prepended to the message array when sending requests.
- The system prompt MUST persist across messages within a session.
- The system prompt MUST be editable at any time.

#### Scenario: System prompt sent with request
- **WHEN** a user sets a system prompt and sends a message
- **THEN** the request includes `{"role": "system", "content": "<system prompt>"}` as the first message

#### Scenario: System prompt cleared
- **WHEN** a user clears the system prompt textarea
- **THEN** subsequent requests do not include a system message

### Requirement: Model parameter controls
- The chat interface MUST include temperature control (slider or input, range 0-2, default 1.0).
- The chat interface MUST include max tokens control (input, default null/unlimited).
- Parameter controls MUST be visible above the message input.
- Parameter values MUST be sent in the chat completion request.

#### Scenario: Temperature applied
- **WHEN** a user sets temperature to 0.5 and sends a message
- **THEN** the request includes `"temperature": 0.5`

#### Scenario: Max tokens applied
- **WHEN** a user sets max tokens to 100 and sends a message
- **THEN** the request includes `"max_tokens": 100`

### Requirement: Provider and latency visibility
- Each assistant response MUST display the provider name used (e.g., "OpenAI", "Anthropic").
- Each assistant response MUST display the response latency in seconds.
- Provider and latency information MUST appear in the message footer.

#### Scenario: Provider displayed
- **WHEN** a response is received from OpenAI
- **THEN** the message shows "Provider: OpenAI" in the footer

#### Scenario: Latency displayed
- **WHEN** a response takes 1.2 seconds
- **THEN** the message shows "Latency: 1.2s" in the footer

### Requirement: Markdown rendering
- Assistant responses MUST render markdown content.
- Code blocks MUST include syntax highlighting.
- Inline code, bold, italic, lists, and links MUST be rendered.
- Plain text MUST still display correctly.

#### Scenario: Code block rendered
- **WHEN** an assistant response contains triple-backtick code
- **THEN** the code is displayed in a styled code block with syntax highlighting

#### Scenario: Plain text preserved
- **WHEN** an assistant response contains no markdown
- **THEN** the text displays as plain text without formatting

### Requirement: Conversation management
- The chat interface MUST include a "Clear Chat" button.
- Clicking "Clear Chat" MUST reset the conversation history.
- The system prompt MUST be preserved when clearing the chat.
- The model selection MUST be preserved when clearing the chat.

#### Scenario: Clear chat
- **WHEN** a user clicks "Clear Chat"
- **THEN** all messages are removed and the conversation starts fresh

#### Scenario: Clear preserves settings
- **WHEN** a user clears the chat with a system prompt set
- **THEN** the system prompt remains available for the next conversation
