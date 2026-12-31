# Accord 7 alpha · protocol

Accord carries messages between trusted adapters. The application chooses the peers, assigns jobs and interprets results. This Rust crate builds independently on Windows and Linux. It has no provider, subprocess runner, workflow engine or UI dependency.

## Try it

See [next-request budget negotiation](BUDGET.md) for opt-in consumption profiles, authenticated compaction signals and the matched multi-turn study.

The [adapter handshake](ACK.md) settles a one-job contract before releasing the prompt. The gateway uses the same protocol for stdio and JSON adapters.

From this package directory run `cargo test` and `cargo run --release --example channel`. Inside the full workspace select the crate with `-p accord-protocol`. The example creates a job channel, delivers a job and a binary packet, and returns a byte count. It needs no model, account or server.

## Job channel

A trusted host creates one `packet::pair` per job with two directional grants and an expiry. Keep endpoints inside trusted adapters. A model supplies data only. Check the authenticated message kind before using the body. Grants start empty and cover Chat, Binary, Job, Progress, Result and Cancel independently. Receiving Cancel is a request. The host must stop the work. No kind authorizes code execution, access to files or a tool call.

Each direction gets a separate fresh random 256-bit key. A channel is identified by possession of its endpoint. The host binds the pair to identities and one job. Never fork, clone or restore live channel state. On restart, issue a new pair. There is no public key export, remote handshake or persistent session resumption in this API.

### ACB1 record

| Offset | Bytes | Field |
| --- | ---: | --- |
| 0 | 4 | ASCII ACB1 |
| 4 | 4 | Payload length in bytes, big endian, maximum 4 MiB |
| 8 | 8 | Directional sequence number, big endian, starting at zero |
| 16 | 1 + length | Encrypted kind byte followed by raw payload |
| 17 + length | 16 | ChaCha20-Poly1305 authentication tag |

The entire header is authenticated and visible. The nonce is header bytes 4 through 15. Sequence numbers never repeat under a direction key. The channel refuses counter exhaustion. Kind values 1 through 6 follow the order listed above. Body interpretation belongs to the consumer. The protocol never evaluates data. Framing adds exactly 33 bytes regardless of content.

Use `seal` and deliver frames in order. Retain an outstanding frame for exact retransmission. Never discard a sealed frame and continue with the next sequence. `open` consumes a single record and decrypts in place. `read_from` checks the header before allocating a bounded body. An invalid record leaves the receive counter unchanged. Discard a stream on a read or authentication error. Set transport timeouts separately, since expiry cannot interrupt a blocking read. Dropping the message wipes its backing buffer. The caller owns any copies.

The channel does not detect a missing final message on its own. The host must require an explicit terminal result or account for timeout, cancellation or disconnect. It must also implement any desired acknowledgement, file reassembly, flow control, revocation and durable job deduplication. A peer process outside the trusted host requires a separate authenticated transport and key provisioning design.

## Compatibility

`secure` retains the existing A6 encrypted JSON frames, one-use reply gate and encrypted journal format. Windows uses DPAPI. Linux uses the existing restricted key file. Keep wrapped keys private. The two formats use separate entry points. ACB1 is opt-in and never silently negotiated or downgraded. Existing gateway traffic still uses A6. Encryption ends at the adapter. External providers may see plaintext prompts.
See [verified objectives](OBJECTIVES.md) for optional capacity checks, bounded recovery and independent verification above v1.
