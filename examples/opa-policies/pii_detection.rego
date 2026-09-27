# PII Detection Policy
# Detect PII in request content and trigger redaction.
package gateway.pii

default redact = false

redact {
    contains_pii(input.messages[_].content)
}

contains_pii(content) {
    regex.match(`\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Z|a-z]{2,}\b`, content)
}

contains_pii(content) {
    regex.match(`\b\d{3}[-]?\d{2}[-]?\d{4}\b`, content)
}

contains_pii(content) {
    regex.match(`\b\d{4}[-]?\d{4}[-]?\d{4}[-]?\d{4}\b`, content)
}
