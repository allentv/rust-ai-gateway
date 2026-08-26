## 1. Watch support

- [ ] 1.1 Add a config file-watch helper (mtime/notify-based) in `gateway-config`, exposed as a reloadable load, and verify a changed file is detected in a unit test.

## 2. Validate-before-apply

- [ ] 2.1 On change, load + validate the new config before applying; an invalid reload keeps the previous config and logs the failure, and verify with a corrupted-config test.

## 3. State rebuild

- [ ] 3.1 Define a signature to rebuild rate limiters, cache, auth keys, and routing from a new `GatewayConfig`, and verify existing constructs are replaced atomically.
- [ ] 3.2 Wire the watch loop into `crates/gateway-api` startup with a stop signal, and verify the server reloads on change and shuts down the watcher cleanly.
- [ ] 3.3 Verify `cargo test --workspace` passes and a config change takes effect without restart.