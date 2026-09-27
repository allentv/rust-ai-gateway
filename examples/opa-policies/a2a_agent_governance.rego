# A2A Agent Governance Policy
# Control which A2A agents can be invoked.
package gateway.a2a

default allow = false

# Allow all agents for engineering team
allow {
    input.team == "engineering"
}

# Allow specific agents for other teams
allow {
    input.agent_id == "summarizer"
}

allow {
    input.agent_id == "translator"
}

# Deny access to admin agent for non-admins
deny {
    input.agent_id == "admin"
    input.team != "platform"
}
