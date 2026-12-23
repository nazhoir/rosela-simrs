# ADR 0002: One modular API binary, not microservices

Status: accepted (23 Dec 2026)

The API and the worker are one Rust binary (`rosela-api serve` and `rosela-api worker`) with
clearly bounded modules. It is easy to install at a small hospital, and can be split later if
needed.
