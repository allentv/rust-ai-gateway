# MCP Tool Governance Policy
# Control which MCP tools can be invoked per team.
package gateway.mcp

default allow = false

# Engineering team can use all tools
allow {
    input.team == "engineering"
}

# Support team can only use search and fetch
allow {
    input.team == "support"
    input.tool_name == "search"
}

allow {
    input.team == "support"
    input.tool_name == "fetch"
}

# No team → deny all MCP tools (require team assignment)
