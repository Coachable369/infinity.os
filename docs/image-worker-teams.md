# Native image worker teams

The image-only fixed-membership API reserves available image-eligible APs before it publishes any work. Every callback receives its unique lane and the final participant count. The six service CPUs remain reserved. One to eight participants are supported; all helpers must retire before the owner can free its context.

The existing variable-width image fork/join API remains unchanged. Barrier-based engines must use the new team API instead of assuming that every requested helper is available. The C adapter contains failures on each CPU stack and releases other lanes from barriers before propagating an error to the owner. It falls back to a single participant when no team callback is configured.

Behavioral evidence:

- `20261207T223050580377Z-999.json`: production Rust worker scheduling with partial capacity, unique membership, cancellation, cleanup, reuse and reserved-service scheduling passed. The editor assistant checks passed separately in that run.
- `20261207T224512671071Z-1457.json`: production C team adapter with one through six actual host proof threads, failure propagation, join completion, reuse and serial fallback passed. Only CPU identity is replaced by a stable thread identity in this test.

This API is infrastructure for the image-engine candidate. The installed backend and packaged image model have not been switched. These tests do not establish installed visual accuracy or runtime performance.
