# Accord 7 alpha · adapter handshake v1

The protocol owns agreement and the gateway owns adapter-specific translation. A trusted host supplies the configuration, including the executable arguments. Never pass an untrusted roster or model-generated commands to the gateway.

## Session lifecycle

1. **Bootstrap.** One fresh gateway process supplies its existing OS-wrapped A6 key over local pipes. This is the trust boundary. It is not a network identity service.
2. **HELLO.** The caller sends an encrypted adapter configuration and requested contract on a fresh session ID. The job remains on the caller side. v1 uses exact agreement. Unsupported requirements fail closed.
3. **ACK.** The gateway resolves the adapter profile, opens the configured runtime session if required and checks its expected fields. Only then does it transmit the encrypted acknowledgement. The host verifies the session ID, version and complete contract. A failed exchange produces no Ready handle and there is no fallback.
4. **JOB.** The first authenticated job confirms acceptance. Only Ready can send it. A binding fixes runtime, optional provider and model identity, independent input and output types, UTF-8 encoding, size and timeout limits, policy fingerprint and one job plus one result. No in-band changes, tool grants or streaming are offered.
5. **RESULT.** The adapter checks configured identity fields on the actual response before extracting content. The responder validates the negotiated output type and size. The gateway attempts configured cleanup before sending the result. Dropped pipes, timeout, failed cleanup or invalid responses are failures. Hard process termination can still leave remote resources. Adapters should provide server-side expiry.

The Rust handles are consumed at each transition. Use fresh keys and processes for fresh jobs. A retry needs a new session and application-level idempotency. A session exists for one job. ACB1 binary channels are independent. Older gateways that send the prompt with their first packet are incompatible with this handshake. Deploy the caller and gateway together. The A6 envelope and existing journals are unchanged.

## Adapter binding

OpenCode-style JSON adapters with a model object and parts path already declare providerID and modelID. Both must match the response metadata. Other JSON adapters can add a binding using JSON pointers into the returned envelope, for example

```json
{
  "binding": {
    "runtime": "sample",
    "provider": "fixture",
    "model": "calculator",
    "provider_pointer": "/route/origin",
    "model_pointer": "/route/name"
  }
}
```

The adapter's own request template must target that model. The gateway cannot infer how a new API selects a model. A generic stdio or JSON adapter without identity metadata returns null identity. Treat such a session as anonymous. A policy fingerprint covers the configured open.expect value. No adapter can attest a provider's internal implementation. The ACK confirms a configured route. Only subsequent metadata confirms the reported respondent.

## Checks

Run `cargo test --locked --workspace` and `cargo run --locked -p accord-gateway --example verify_ack`. The latter runs local fixture subprocesses for success, wrong provider, wrong model, policy refusal, cancellation, and malformed input. It checks invocation and cleanup. No credentials or model calls are needed.

Use `cargo run --locked -p accord-gateway --example connect` with trusted JSON on stdin containing config, format, optional response and prompt. Supported formats are text and json. The result carries a receipt with a session fingerprint and handshake duration in microseconds. The timer starts after spawning the gateway and includes runtime setup. A matching receipt does not by itself establish task correctness.

## Validation record

On Windows the clean release candidate passed the 44 default workspace tests, the separately enabled status matrix and six offline process fixtures. Clippy passed for protocol and gateway targets with warnings denied. Two isolated OpenCode smoke calls returned the expected numeric answer and matched the requested provider and model. The release example reported 312 ms for negotiation and 2.12 seconds end to end on that single request. This is a compatibility check, not a latency benchmark. The running research harness and its broker remained pinned.
