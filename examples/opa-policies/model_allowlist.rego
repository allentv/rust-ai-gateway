# Model Allowlist Policy
# Only allow approved models for gateway requests.
package gateway.auth

default allow = false

allow {
    input.model == "gpt-4"
}

allow {
    input.model == "gpt-4-turbo"
}

allow {
    input.model == "claude-3-opus-20240229"
}

allow {
    input.model == "claude-3-sonnet-20240229"
}
