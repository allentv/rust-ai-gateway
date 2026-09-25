## Purpose

Provide an aggregate usage dashboard that shows time-series statistics, cost trends, and usage patterns to help administrators understand gateway usage and optimize costs.

## ADDED Requirements

### Requirement: Usage dashboard tab
- The playground UI MUST include a "Usage" tab in the navigation.
- The usage dashboard MUST be accessible to admin users only.
- Non-admin users MUST NOT see the Usage tab.

#### Scenario: Admin sees usage tab
- **WHEN** an admin user logs in
- **THEN** the "Usage" tab is visible in the navigation

#### Scenario: Non-admin does not see usage tab
- **WHEN** a non-admin user logs in
- **THEN** the "Usage" tab is not visible

### Requirement: Usage statistics display
- The dashboard MUST show total requests (today, this week, this month).
- The dashboard MUST show total tokens used (today, this week, this month).
- The dashboard MUST show total cost (today, this week, this month).
- Statistics MUST be displayed in card format at the top of the dashboard.

#### Scenario: Today's statistics
- **WHEN** a user views the dashboard
- **THEN** today's requests, tokens, and cost are displayed

#### Scenario: Time period selection
- **WHEN** a user selects "This Week"
- **THEN** the dashboard shows aggregated statistics for the current week

### Requirement: Usage by model breakdown
- The dashboard MUST show a breakdown of usage by model.
- The breakdown MUST include request count, token count, and cost per model.
- The breakdown MUST be displayed as a table or chart.

#### Scenario: Model breakdown table
- **WHEN** a user views the dashboard
- **THEN** a table shows each model with its request count, tokens, and cost

### Requirement: Usage over time visualization
- The dashboard MUST include a line chart showing requests over time.
- The chart MUST support day, week, and month granularity.
- The chart MUST show token usage and cost as separate lines.

#### Scenario: Daily usage chart
- **WHEN** a user selects "Day" granularity
- **THEN** the chart shows hourly request counts for the current day

### Requirement: Usage data API endpoint
- The gateway MUST expose `GET /v1/usage/stats` for aggregate statistics.
- The endpoint MUST accept query parameters: `period` (day, week, month), `model` (optional filter).
- The endpoint MUST require admin authentication.

#### Scenario: Query daily stats
- **WHEN** an admin sends `GET /v1/usage/stats?period=day`
- **THEN** the response includes today's aggregated statistics

#### Scenario: Query with model filter
- **WHEN** an admin sends `GET /v1/usage/stats?period=week&model=gpt-4`
- **THEN** the response includes only GPT-4 usage for the current week
