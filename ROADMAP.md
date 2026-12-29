# Engineering priorities

Use these outcomes to prioritize work. Track implementation status and dates in the issue tracker.

1. **Reliable game sessions.** Keep one owner for League connections and overlay lifetime. Recover from a broken pipe without duplicating windows, watchers or game-side writes.
2. **Predictable resource use.** Meet the [memory and latency budgets](docs/performance.md) on repeatable workloads. Profile the overlay separately from the service and desktop.
3. **Recoverable distribution.** Verify updates before applying them. Preserve settings and favorites. Test rollback and removal against both distribution formats.
4. **Accessible, consistent views.** Cover keyboard focus, scaling and narrow layouts. Share presentation models across views and keep large tabs independently testable.
5. **Maintainable builds.** Keep the dependency graph small, review advisories and reduce formatting exemptions. Require reproducible Windows builds and clear ownership for new dependencies.

Use the [desktop acceptance criteria](PLAN-GPUI.md) to evaluate candidates.
