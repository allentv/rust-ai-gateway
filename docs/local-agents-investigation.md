# Local Agents — Investigation Findings

Status: **investigation abandoned**. Local agents for tiny mechanical tasks do not currently work
end-to-end. Findings documented here for a future retry.

## Goal

Run harness agents (specifically the low-reasoning `sonic` type) on a local model, so tiny,
very specific, reasoning-free tasks execute without remote LLM cost.

## Environment

- **om rep**: `omp` CLI v18.0.6 at `/home/allen/.local/bin/omp`
- **local model server**: Ollama, installed at `/usr/local/bin/ollama`, server up on
  `http://localhost:11434`
- **Models pulled**:
  - `granite4.1:3b` (2.1 GB) — intended target for the `sonic` agent
  - `gemma4:e4b` (9.6 GB)

## What was configured

`.omp/config.yml` (project root) maps the low-reasoning agent type to the local model:

```yaml
task:
  agentModelOverrides:
    sonic: ollama/granite4.1:3b
```

## What was verified working

1. **Raw inference works.** Direct ollama API call to `granite4.1:3b` returns output:
   - Prompt `"Reply with exactly: OK"` → response `"OK"`, `done_reason:"stop"`
   - ~2 s latency including cold model load (`load_duration` visible in response)
   - So the local model itself serves completions correctly.

## What failed

2. **Harness-spawned agent does not complete.** Spawned a `sonic` agent
   (`LocalCountProbe`) on a trivial mechanical task: enumerate the 5 top-level files of
   `crates/gateway-core/src`. The job stayed `[task] ... running` for ~7+ minutes of waits
   across multiple `hub` intervals and never yielded a result. It was canceled manually.

   The task was deliberately trivially: no edits, read-only listing, single acceptance
   criterion. A local 3B model at 2 s/token generation cannot sustain the agentic
   multi-step tool-call loop the harness requires; it stalls rather than completing.

## Likely causes (unverified hypotheses)

- 3B-class model cannot reliably follow the harness agent protocol (tool schemas,
  multi-turn acting) even for trivial tasks.
- The ollama integration may need a specific adapter/format for the agent stream; raw
  `api/generate` success does not prove the harness's agent request shape is supported.

## Abandoned

Ongoing investigation (hanging `sonic` probe) was cancelled and not pursued further.
No files were modified by the probes.

## Related tracking

- OpenSpec (project requirements tracking) was NOT set up — `openspec` CLI is not
  installed in this environment.