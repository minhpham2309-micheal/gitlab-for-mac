# Changelog

All notable changes to **GitLab for Mac** are documented in this file.

## v0.2.0 (Canary)

### Highlights

- **Multi-Repo Browser Tabs:** Open and work across multiple GitLab repositories concurrently inside one native GPUI window via a custom Pajamas-styled browser tab bar below the title bar.
  - **Per-Tab State Preservation:** Switching tabs keeps Merge Request diffs (Unified/Split), unsent MR & Issue comment drafts, CI/CD job log buffers, open files, tree state, Groups Explorer paths, and per-tab Back/Forward history intact.
  - **Smart Deduplication & Lifecycle:** Opening a repository that already has an open tab focuses that tab instead of duplicating it, auto-closes stray blank launcher tabs, and caps live tab views at 8 via LRU eviction while sparing tabs with unsent drafts.
  - **Host-Scoped Tab Sessions:** Tabs belong to the active GitLab host. Switching hosts snapshots the previous host's tabs with `owner_user` isolation and atomic `0600` persistence, tears down caches/views cleanly, and restores your tabs on return or restart.
  - **Paused Background Polling:** Hidden tabs pause all CI pipeline, job trace, MR pipeline hydration, and mergeability recheck pollers without wiping loaded state, resuming seamlessly on focus.
- **Browser-Standard Tab Shortcuts & Updated Bindings:**
  - `⌘T` New Tab · `⌘W` Close Tab · `⌘⇧T` Reopen Closed Tab
  - `⌘1`–`⌘8` Switch to Tab 1–8 · `⌘9` Switch to Last Tab · `⌃Tab` / `⌃⇧Tab` & `⌘⇧]` / `⌘⇧[` Cycle Tabs
  - Reassigned shortcuts: `⌘O` Fuzzy Find File (was `⌘T`) and `⌘⇧D` Toggle Dark/Light Theme (was `⌘⇧T`).
  - Added a dedicated **Tabs** group to the Command Palette (`⌘K`), middle-click close, right-click tab context menu (`Close tab`, `Close other tabs`, `Close tabs to the right`, `Reopen closed tab`), and an overflow **All tabs** dropdown.
- **GitLab 18 Studio UI Parity (included since `v0.1.0`):**
  - GitLab 18 Studio dark & light Pajamas shell, floating panels, unified breadcrumbs, native Groups & Subgroups Explorer, 5-column Pipelines table & collapsible Job Log drawer, date-grouped Commits timeline, Branches/Tags overhaul, searchable Git revision dropdown, 2-column Releases cards, MR Changes nested file tree, To-Do snooze/bulk actions, and Work Items detail view.
- **Security & Isolation Hardening:**
  - Strict cross-tab/cross-screen destructive confirmation guards across both shell actions and all view-owned dialogs (automatically dismissing dialogs on tab, screen, or host transitions).
  - Unauthenticated login and Add Account overlays strictly block workspace/tab shortcuts while preserving live tab views and unsent drafts if Add Account is canceled.
  - Removing a saved account permanently clears its saved `host_tabs` entry without resurrection, and host switches clear cached `current_user`, `ImageCache`, and `RepoCache`.
