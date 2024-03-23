# Carrier LLM Clients

Carrier `llm client` declarations let a service call an LLM with a typed tool surface that stays
inside the Carrier compiler contract. Tool parameter schemas are generated from Carrier types and
emitted into both the manifest and OpenAPI metadata.

## Current Shape

```carrier
type SupportReplyRequest {
  message: String
  conversation_id: String?
}

type SupportTicketDraft {
  subject: String
  priority: String
  summary: String
}

fn search_help_docs(term: String) -> String[] {
  return [term, "billing", "password reset"]
}

action get_support_profile() -> MeResponse {
  let actor = auth.current_user()
  return {
    id: actor.id
    email: actor.email
    name: actor.name
  }
}

llm client SupportAgent {
  provider: env("LLM_PROVIDER", "openai")
  wire_format: env("LLM_WIRE_FORMAT", "openai")
  model: env("LLM_MODEL", "gpt-4.1-mini")
  api_key: env("LLM_API_KEY", "replace-me")
  base_url: env("LLM_BASE_URL", "https://api.openai.com")
  api_path: env("LLM_API_PATH", "/v1/chat/completions")
  max_tokens: env_int("LLM_MAX_TOKENS", 600)
  max_turns: env_int("LLM_MAX_TURNS", 8)
  temperature: 0.2
  system_prompt: "You are a concise support assistant."
  budget_per_tenant_per_day_usd: 5.0
  over_budget_behavior: downgrade("SupportAgentFallback")
  tool search_help_docs(term: String) -> String[] = search_help_docs
  tool get_support_profile() -> MeResponse = get_support_profile
}

llm client SupportAgentFallback {
  provider: "openai"
  wire_format: "openai"
  model: "gpt-4.1-mini"
  api_key: env("OPENAI_API_KEY", "replace-me")
  base_url: "https://api.openai.com"
  api_path: "/v1/chat/completions"
}

llm client routed RoutedSupportAgent {
  primary: SupportAgent
  fallback: SupportAgentFallback
  route_by: cost_vs_latency(target_per_request_usd: 0.05)
  on_primary_outage: fallback
  on_rate_limit: fallback
  on_budget_pressure: fallback
}

route POST "/support/draft" protect Auth -> SupportTicketDraft {
  input: SupportReplyRequest

  handler {
    return SupportAgent.respond_as(SupportTicketDraft, {
      user_prompt: input.message
      conversation_id: input.conversation_id
    })
  }
}
```

## Runtime Model

- `respond(...)` returns a built-in `LlmResponse` with:
  - `text`
  - `provider`
  - `model`
  - `conversation_id`
  - `tool_calls`
  - `input_tokens`
  - `output_tokens`
  - `total_tokens`
  - `stream_path`
- `stream(...)` returns the same `LlmResponse` shape but also emits Carrier realtime events on the
  generated llm stream path for that client.
- preferred:
  - `respond_as(TypeName, ...)` asks the runtime to obtain a structured object matching the named
    Carrier type and returns that typed value directly.
- legacy, still supported:
  - `respond_as("TypeName", ...)`
- tool calls are executed through generated Carrier dispatch code, not ad hoc JSON handlers.
- generated tool dispatch reapplies auth and DB policy context before executing the bound tool.
- successful tool calls are written to `carrier_audit_log` as `llm_tool_call` with metadata
  including `client`, `tool`, `conversation_id`, `input`, `output`, `duration_ms`, and
  `tokens_used`.
- Carrier now persists transcript state in:
  - `carrier_llm_conversations`
  - `carrier_llm_messages`
- `finetune` declarations can curate those persisted conversations into provider fine-tuning
  datasets; see [Fine-Tuning](finetuning.md).
- `conversation_id` is no longer metadata-only. When supplied, later calls continue that persisted
  conversation history. When omitted, Carrier generates a new id and returns it in the response.
- `budget_per_tenant_per_day_usd` enables per-tenant daily budget enforcement for that client.
- `over_budget_behavior` currently supports:
  - `"fail"`
  - `fail("custom_error_code")`
  - `downgrade("OtherClient")`
- the runtime evaluates the tenant’s current-day spend before each upstream request, using the
  persisted conversation usage totals and built-in model pricing tables.
- downgrade switches to the fallback client before the upstream call and keeps the same generated
  request/tool surface for the current Carrier call site.
- routed clients are declared with `llm client routed Name` and explicit target clients:
  - `primary: OtherClient`
  - `fallback: BackupClient`
  - `fallbacks: [BackupClient, LastResortClient]`
- routed clients do not hide provider configuration. Each target remains a normal `llm client`
  with its own provider, wire format, model, API key, base URL, and budget settings.
- `on_primary_outage: fallback` retries on upstream timeout and `5xx` failures.
- `on_rate_limit: fallback` retries on upstream `429` failures.
- `on_budget_pressure: fallback` works with `route_by: cost_vs_latency(...)` and may choose the
  first fallback before the upstream call when the primary's estimated request cost is above the
  configured `target_per_request_usd`.
- fallback preserves the supplied or generated `conversation_id`; the routed client owns the
  persisted conversation and stream path while the selected target supplies provider/model details.
- provider-specific tool behavior and structured-output differences are still the responsibility of
  the declared target clients.

## Manifest And OpenAPI

Carrier currently emits:

- `.carrier/manifest.json`
  - top-level `llm_clients`
  - per-tool parameter and output schemas
  - `wire_format`, `base_url`, and `api_path`
  - `max_turns`
  - budget metadata
  - routing metadata
  - generated llm realtime stream metadata
- `/openapi.json`
  - top-level `x-carrier-llm-clients`

This metadata is intended for tooling, inspection, and AI authoring support.

## Budget Observability

- traces annotate `carrier.llm_budget_limit_usd`, `carrier.llm_budget_spent_usd`,
  `carrier.llm_budget_remaining_usd`, and `carrier.llm_budget_exhausted`
- metrics emit:
  - `carrier.llm.tokens_used`
  - `carrier.llm.budget.remaining_usd`
  - `carrier.llm.budget_exceeded`
  - `carrier.llm.fallback_triggered` with `reason`, `from`, and `to`

## Realtime Streaming

Each `llm client` gets a generated realtime stream surface:

- base path: `/realtime/llm/<client_name_snake_case>`
- endpoints:
  - `GET /.../negotiate`
  - `GET /.../ws`
  - `GET /.../sse`
  - `GET /.../poll`
- use `group=<conversation_id>` when subscribing so the stream is scoped to a single conversation
- event names emitted today:
  - `carrier.llm.<client>.chunk`
  - `carrier.llm.<client>.tool_call`
  - `carrier.llm.<client>.completed`
  - `carrier.llm.<client>.failed`

`stream(...)` uses Carrier’s realtime transport layer. For the best UX, have the caller choose a
`conversation_id`, subscribe first with that group, then trigger the route that calls
`Client.stream(...)`.

## Provider Extensibility

- `provider` is now a logical label for manifest/audit output
- `wire_format` chooses the request/response contract and must currently be one of:
  - `openai`
  - `anthropic`
- `base_url` and `api_path` let you target compatible upstreams without changing Carrier itself
- this is the current extension surface for local gateways, hosted proxies, and provider-compatible
  endpoints

## Current Limits

- tool targets must currently be Carrier `fn` or `action` declarations
- `respond(...)` and `respond_as(...)` both require a payload object with `user_prompt`
- streaming is conversation-scoped through Carrier realtime and currently emits chunk/tool/lifecycle
  events rather than a separate HTTP token stream primitive
- the runtime stops after at most `max_turns` tool-execution turns; the default is `8`
- generic syntax is still not implemented; use `respond_as(TypeName, ...)`

## Durable Agents

Carrier now also supports a first-class `agent` declaration for restart-safe multi-call loops over a
declared `llm client`.

```carrier
type SupportRequest {
  user_prompt: String
  conversation_id: String?
}

llm client SupportAgent {
  provider: "openai"
  wire_format: "openai"
  model: "gpt-4.1-mini"
  api_key: env("OPENAI_API_KEY")
  base_url: "https://api.openai.com"
  api_path: "/v1/chat/completions"
  max_tokens: 4000
  max_turns: 6
  temperature: 0.2
  system_prompt: "Be concise."
}

agent DurableSupportAgent {
  input: SupportRequest
  llm: SupportAgent
  max_iterations: 4
  budget_tokens: 1200
  timeout_seconds: 90
  prompt: input.user_prompt
}
```

Current behavior:

- `AgentName.start(input)` schedules a durable background run and returns its run id.
- `AgentName.status(run_id)` reuses the normal `WorkflowStatus` lifecycle surface.
- `AgentName.result(run_id)` returns the final `LlmResponse`.
- each iteration reuses the persisted `conversation_id` from the previous LLM response
- the loop continues while the response still contains tool calls and both declarative budgets remain
  available
- iteration state and accumulated token usage are stored durably in `carrier_workflow_state`
- agent transitions are also written to `carrier_audit_log` as `agent.iteration` and
  `agent.completed`
- a `ui` declaration may expose an agent as `thread_participant` so a host chat integration can
  bind thread messages to `user_prompt`, map chat-session identity into `CurrentUser`, and route
  replies back through the same thread without handwritten glue

Current limits:

- the agent output is currently always `LlmResponse`
- the loop body is currently a generated repeated `llm client.respond(...)` call, not a
  user-authored multi-step observe/act/reflect block graph

## Authoring Rules

- keep the tool surface small and specific
- bind tools to real Carrier business operations, not ad hoc JSON escape hatches
- prefer `respond_as(...)` when downstream code needs a stable typed result
- use `stream(...)` when the caller needs live progress over Carrier realtime
- use protected routes or auth-aware actions when tool behavior depends on caller identity
- choose and propagate a stable `conversation_id` when the UI wants to subscribe before invoking
  `stream(...)`
- set `wire_format`, `base_url`, and `api_path` explicitly when you are targeting a non-default
  compatible provider
- set `max_turns` deliberately; leave it low for bounded helpers and raise it only when the tool
  loop genuinely needs more room
- keep `system_prompt` short, operational, and grounded in the available tools
- use `carrier eval optimize <eval-name> --llm-client <client>` when you want Carrier to search a
  small set of inspectable `system_prompt` variants against a declared eval; the optimizer reuses
  the eval harness, consults recent persisted conversation rows when available, and writes a reviewable
  recommendation report instead of mutating source automatically
