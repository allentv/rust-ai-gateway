## 1. Chat Interface Enhancements

- [x] 1.1 Add system prompt textarea above message input
  - Verify: System prompt appears in chat view, persists across messages

- [x] 1.2 Add temperature slider (0-2, default 1.0)
  - Verify: Slider visible, value sent in request body

- [x] 1.3 Add max tokens input (default null)
  - Verify: Input visible, value sent in request body when set

- [x] 1.4 Display provider name in message footer
  - Verify: "Provider: OpenAI" shown after response

- [x] 1.5 Display response latency in message footer
  - Verify: "Latency: 1.2s" shown after response

- [x] 1.6 Add markdown rendering for assistant responses
  - Verify: Code blocks render with syntax highlighting

- [x] 1.7 Add "Clear Chat" button
  - Verify: Messages cleared, system prompt preserved

## 2. API Key Management Enhancements

- [x] 2.1 Add rate limit field to key creation form
  - Verify: Rate limit sent in creation request

- [x] 2.2 Add metadata field to key creation form
  - Verify: Metadata JSON stored and displayed

- [x] 2.3 Add rate limit display in key list table
  - Verify: Rate limit shown per key

- [x] 2.4 Add edit button for rate limit and metadata
  - Verify: Changes reflected in list after edit

- [x] 2.5 Add expandable key row with request history
  - Verify: Last 10 requests displayed when expanded

## 3. Usage Dashboard

- [x] 3.1 Add "Usage" tab to navigation
  - Verify: Tab visible for admin users only

- [x] 3.2 Add usage statistics cards (today/week/month)
  - Verify: Requests, tokens, cost displayed per period

- [x] 3.3 Add usage by model breakdown table
  - Verify: Table shows per-model statistics

- [x] 3.4 Add usage over time line chart
  - Verify: Chart displays with day/week/month granularity

- [ ] 3.5 Extend `GET /v1/usage/stats` with period and model filters
  - Verify: API returns filtered aggregate data
  - Note: Requires core telemetry module changes (DailyUsage time-based queries). Frontend period selector is implemented; backend returns all-time stats until telemetry is extended.

## 4. Operations Dashboard

- [x] 4.1 Add "Operations" tab to navigation
  - Verify: Tab visible for admin users only

- [x] 4.2 Add cache statistics display
  - Verify: Hit rate, hits, misses, size displayed

- [x] 4.3 Add cache clear button
  - Verify: Cache cleared, stats reset

- [x] 4.4 Add error rate monitoring display
  - Verify: Error rate and breakdown shown

- [x] 4.5 Add recent errors list
  - Verify: Last 10 errors displayed with metadata

- [x] 4.6 Add provider health status display
  - Verify: Each provider shows health status

- [x] 4.7 Add manual health check button
  - Verify: Health check performed on click

- [x] 4.8 Add auto-refresh (30s) and manual refresh button
  - Verify: Statistics update automatically

## 5. Provider Management UI

- [x] 5.1 Add "Providers" tab to navigation
  - Verify: Tab visible for admin users only

- [x] 5.2 Add provider list display
  - Verify: Providers shown with name, base URL, model count, status

- [x] 5.3 Add expandable model list per provider
  - Verify: Models shown when provider row expanded

- [x] 5.4 Add "Add Provider" button and form
  - Verify: Form opens, validates, sends POST /v1/providers

- [x] 5.5 Add "Edit" button per provider
  - Verify: Form opens with pre-filled data, sends PUT /v1/providers/{name}

- [x] 5.6 Add "Remove" button with confirmation
  - Verify: Confirmation dialog, sends DELETE /v1/providers/{name}

- [x] 5.7 Add "Check Health" button per provider
  - Verify: Health check performed, status updates

- [x] 5.8 Add enable/disable toggle per provider
  - Verify: Toggle updates provider enabled state

## 6. Backend API Extensions

- [x] 6.1 Add `GET /v1/keys/:id/requests` endpoint
  - Verify: Returns last 10 requests for a key

- [x] 6.2 Add `GET /v1/errors/stats` endpoint
  - Verify: Returns error rate and breakdown

- [x] 6.3 Add `GET /v1/providers/health` endpoint
  - Verify: Returns health status for each provider

- [x] 6.4 Add `POST /v1/providers/:name/health` endpoint
  - Verify: Triggers health check and returns result

## 7. Polish and Testing

- [ ] 7.1 Test markdown rendering with various content
  - Verify: Code blocks, lists, links render correctly

- [ ] 7.2 Test parameter controls with edge cases
  - Verify: Temperature 0 and 2 work, max tokens respected

- [ ] 7.3 Test dashboard responsiveness
  - Verify: Layout works on different screen sizes

- [ ] 7.4 Test RBAC for dashboards
  - Verify: Non-admin users cannot access Usage/Operations/Providers tabs

- [ ] 7.5 Test provider management CRUD
  - Verify: Add, edit, remove, health check work end-to-end

- [x] 7.6 Update playground-ui spec with new requirements
  - Verify: Spec reflects implemented features
