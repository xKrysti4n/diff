# 001 · Native desktop presentation

**Decision** Use GPUI for the Windows desktop. Keep shared components in diff-ui and reusable image generation in diff-graphics.

The interface must support dense tables, keyboard navigation and fast browsing while the game is running. GPUI gives the desktop explicit ownership of rendering and window resources. The cost is maintaining native layout, focus, font loading and scaling behavior.

Validate the decision with the [visual checks](../testing.md) and [performance budgets](../performance.md). Package fonts and icons independently of any alternate frontend.
