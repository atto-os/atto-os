# Headless RTOS foundation roadmap

1. Establish shared contracts and deterministic event model (atto-os-spec, atto-os-simulator).
2. Build minimal freestanding Atto guest using existing atto-lang compiler work; Rust bootstrap fallback, no false Atto boot receipt.
3. Record/replay a pinned QEMU guest (atto-os-hypervisor).
4. Add bounded kernel scheduling and Volucro integration using volucro/tenant-spec, not a second tenant ABI.
5. Add headless services and portable SDK bindings; no desktop scope.
6. Qualify physical timing, schedulability, resource budgets and isolation separately.

Use atto-os-conformance evidence classes and atto-os-verification bounded models. Keep native kernel builds independent of host simulation. Pin compatible revisions at integration time. All milestones are unexecuted until evidence is attached. Rust is the preferred non-Atto implementation, C++ secondary.
