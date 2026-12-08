# Changelog

All notable changes to **GitLab for Mac** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.8.2] - 2026-12-08

### Fixed

- **Bordered Avatar Corner Clipping:** Sized cached `img` layers concentrically inside `.border_1()` frames (`size - 2px`, inner corner radius `radius - 1px`, centered without redundant rectangular `overflow_hidden` clipping) in both `render_avatar` and `render_entity_avatar`, eliminating right/bottom-edge corner clipping on user, group, and project avatars across the app.

## [0.8.1] - 2026-12-08

### Fixed

- **Manage Activity & Members UI Parity with GitLab Web:**
  - **Shared Pajamas Primitives:** Mapped `GlButton` `Default + Secondary` to `button.default.primary` (restoring borders on secondary default buttons), added square icon-only sizing, tooltip support, and `13px` typography on `Small` buttons; added `GlDisclosureDropdown::trigger_element` / `icon_only` and `32px` default trigger height; unified `GlFilteredSearch` to `32px` with a flat `border_l_1` submit button and `.default` DTCG token lookups; added `GlTabs::actions` and `GlAvatarSize::Px40`.
  - **Activity Screen (`/-/activity`):** Replaced `GlScrollableTabs` with full-width `GlTabs` and icon-only RSS (`Subscribe to RSS feed` tooltip), refresh, and open-web buttons; aligned event rows to upstream `.project-activity-item` (`32×32px` avatars with a centered `2px` vertical timeline connector between events, no horizontal row borders or duplicate commit/note left borders); formatted push commits as `<short_sha> · <title>` in `GITLAB_MONO_FONT` with inline `Compare` links, capitalized action phrases, semantic icon colors, and inline quoted titles.
  - **Members Screen (`/-/project_members`):** Rebalanced table columns so `Account` gets generous width (`flex_1`, `min_w(210px)`) with horizontal overflow safety, upgraded avatars to `48×48px` across Members, Groups, and Access requests, aligned header subtitle copy and `32px` header CTAs, wrapped filter + single-bordered `32px` sort controls in a flush `bg_subtle` toolbar, fixed editable `Role` chevron direction (`Role ⌄`) and plain-text read-only roles with popovers, added `calendar` icon triggers for editable `Expiration` dates (`—` when read-only), mapped GitLab status emoji shortcodes (`palm_tree` → `🌴`), simplified `Activity` cells to icon+date rows (`assignee`, `check`, `hourglass` with tooltips), and switched row menus to borderless `ellipsis_v` (`⋮`) buttons (including Labels).

## [0.8.0] - 2026-12-07

### Added

- **Native Manage Sidebar Section (`Activity`, `Members`, `Labels`):**
  - Promoted **Manage** in the Super Sidebar from an external web link to a native `NavSection::Manage` (`Screen::Activity`, `Screen::Members`, `Screen::Labels`) with per-tab state isolation, Pinned/NavHistory (`⌘[`/`⌘]`), and Command Palette (`⌘K`) actions (`GoActivity`, `GoMembers`, `GoLabels`).
  - **Activity Screen:** Added all 8 GitLab activity tabs (`All`, `Push events`, `Merge events`, `Issue events`, `Comments`, `Wiki`, `Designs`, and `Team` via concurrent `joined`/`left`/`expired` fetch), origin-pinned `.atom` RSS & SHA-validated compare links, push commit summaries, `EventNote` comment targets, keyset pagination, and native deep-links to MRs, Issues (with closed/older `issue_detail` fallback), Branches/Tags, and Commits (`select_sha`).
  - **Members Screen:** Added a 6-column Pajamas members table (`Account`, `Source`, `Role`, `Expiration`, `Activity`, `Actions`) across `Members`, `Direct members`, `Groups`, and `Access requests` tabs with live `GlFilteredSearch` + sort controls, cursor-paginated GraphQL `projectMembers` (`DIRECT`, `INHERITED`, `INVITED_GROUPS`) with automatic REST overlay fallback (`404`/`405`/`501`/GraphQL errors only), clickable inherited/shared group deep-links to `Screen::Groups`, and role-gated Maintainer/Owner workflows (debounced `Invite members` / `Invite a group` modals, single active-row Role/Expiration editor, and guarded `Remove member`, `Leave project`, `Remove shared group`, `Approve`, and `Deny` flows with post-Leave cache/tab cleanup).
  - **Labels Screen:** Added `Active`, `Archived`, and `Subscribed` tabs (`with_counts=true` + pagination + GitLab 16.x client-side `archived` compatibility), Prioritized vs Other label grouping, regular & scoped `GlLabel` pills, inline New/Edit label form (14 GitLab color presets, live preview, `LabelFormBreadcrumb`, diff-based `has_unsent_draft`), Subscribe, Prioritize (`priority: null`), guarded Archive/Unarchive/Delete, `TypedName`-confirmed `Promote to group label`, and guarded 8-label `Generate a default set of labels` action.
  - Added UI-free `src/gitlab/` Manage data models, APIs, permission matrices (`direct_access_level`, `can_manage_members`, `can_manage_labels`, `can_promote_labels`, `can_leave_project`), unit tests (`src/gitlab/manage_tests.rs`), and headless GPUI integration tests (`tests/gpui_manage_tests.rs`).

### Fixed

- **Pajamas Widgets, Transport Redaction & Deep-Link Safety:**
  - Hardened `GlLabel::parse_label_hex` against non-ASCII UTF-8 slicing panics, upgraded `ConfirmContextGuard` to evaluate live `&App` state, added `GlModal` scroll/dynamic disabled+loading hooks, added `GlDatepicker::disabled`, and fixed `GlFilteredSearch` (`"go"` submit, token remove/clear callbacks, `key=` prefix preservation, deferred z-order, outside-click dismiss) and `GlSearchBoxByClick` (clear/Esc submit).
  - Fixed `GitLab::send_paginated` to redact active tokens via `send_page` (`from_status_redacted`), consolidated GraphQL transport in `GitLab::post_graphql` with an 8 MiB payload cap, and added origin-pinned `validate_origin_url` / `safe_open_gitlab_url`.
  - Fixed `IssuesView::load_list` to clear `list_task` on completion so SWR revalidation and `ProjectInvalidated` reloads remain active, and prevented `CommitsView::load_page` from overwriting an active deep-linked commit diff.

## [0.7.2] - 2026-12-04

### Added

- **Complete Pajamas Empty State & HTTP Error Illustrations (`403`–`503`):**
  - Added `src/gpui_app/pajamas/foundations/error_state.rs` mapping GitLab HTTP error codes (`401/403`, `404`, `409`, `422`, `429`, `500`, `502`, `503/504`) and network/API errors to their official Light/Dark `@gitlab/svgs` illustrations (`error/error-403-lg` .. `error/error-503-lg` and `status/status-fail-md`).
  - Wired Light/Dark Pajamas illustrations across all empty pages, unselected panes, and error views: **Projects** (`empty-projects-md` / `empty-projects-starred-md` / `empty-search-md`), **Groups** (`empty-groups-md` / `empty-subgroup-md` + error state + skeleton), **Overview & Repository** (`empty-projects-md`, `empty-artifacts-sm`, `empty-snippets-md`, `empty-search-md`, and HTTP error states on file load), **Merge Requests** (`empty-merge-requests-md`, `empty-commit-md`, `empty-pipeline-md`, `empty-activity-md`, and discussions error state), **Work Items** (`empty-issues-add-md`, `empty-issues-md`), **Branches / Tags / Commits** (`empty-commit-md`, `empty-package-md`, `empty-search-md`, and commit diff HTTP error illustration), **Pipelines** (`empty-pipeline-md`, `empty-job-not-triggered-md`, `empty-chart-md`), **Schedules / Runners / Releases / Code Search / To-Dos** (`empty-schedule-md`, `empty-cloud-md`, `empty-package-md`, `empty-search-md`, `empty-todos-all-done-md`), plus shimmering `GlSkeletonLoader` placeholders on Groups, Commits, Schedules, Runners, Code Search, and File/Diff loading.
  - Added an **HTTP Error Illustrations (403–503)** showcase section at the top of **Pajamas Catalog → Illustrations (253)** and verified every wired empty/error illustration path in both Light and Dark modes inside `tests/pajamas_integration.rs`.

## [0.7.1] - 2026-12-04

### Added

- **App-Wide Pajamas Motion & Transition Polish:**
  - Added smooth `200ms OutCubic` enter fade + glide transitions (`enter_fade`, `enter_fade_slide_y`, `enter_fade_slide_x`) across screen & tab switches (`AppShell`), the Studio Right Workspace Panel (`⌘⇧\`), Command Palette (`⌘K`), Find File Modal (`⌘O`), Software Update Modal, Pipeline Detail tabs, Pipeline Job Log Drawer, and Pajamas Design System Catalog sections — all automatically honoring macOS **Reduce Motion**.
  - Added `GlAnimatedSidebarIcon` to the left sidebar collapse control and `GlAnimatedSortIcon` to the Projects sort direction control.
  - Upgraded Projects, Merge Requests, Branches, Tags, and Find File loading states to continuous shimmering `GlSkeletonLoader` placeholders.

### Fixed

- **Pajamas Catalog Motion Playground & Theme Sync:**
  - Fixed `GlConfetti` overlay sizing (`absolute inset-0`) and per-trigger animation key so clicking **Trigger GlConfetti** launches a visible multi-color particle burst every time.
  - Enabled `GlAnimatedUploadIcon`, `GlAnimatedLoaderIcon`, and `GlAnimatedDuoChatIcon` looping playback by default in **Motion & Animated Icons**, added `GlLoadingVariant::Dots` preview, and propagated the local `MotionContext` override to all loaders, progress bars, animated numbers, skeletons, and confetti.
  - Kept the Pajamas Catalog secondary window theme synchronized with the active Pajamas palette across Light/Dark switches.

## [0.7.0] - 2026-12-04

### Added

- **Full Native GitLab Pajamas Design System & Animation Engine:**
  - Pinned and verified official Pajamas assets (`@gitlab/ui@143.2.0`, `@gitlab/svgs@3.175.0`, `@gitlab/fonts@1.3.1`) compiled and deflate-compressed (`flate2` pure-Rust `rust_backend`) into the standalone binary at build time: 1,120 Light & 1,120 Dark DTCG tokens, 511 monochrome icons, 253×2 Light/Dark multi-color illustrations, 188 multi-color file icons, 124 logos, and 10 static TrueType faces.
  - Added the Pajamas Motion Engine with live macOS **Reduce Motion** synchronization (`NSWorkspace` / window activation), all 13 vector `GlAnimated*Icon` components, `GlLoadingIcon` (Spinner & 3-dot), `GlSkeletonLoader`, `GlProgressBar`, `GlAnimatedNumber`, and `GlConfetti`.
  - Implemented the complete Pajamas component & pattern library under `src/gpui_app/pajamas/`: core actions/badges/labels/avatars/toggles/alerts/banners/broadcasts/cards/accordions/empty states/hardened `ammonia` Markdown, navigation/tree/overlays (`GlModal`, `GlDrawer`, `GlPopover`, `GlTooltip`), dropdowns/filtered search, all 16 Form Elements + multi-step template, virtualized tables, utilities (7/7) & directives (5+2), 13 Data Visualization charts + `GlMiniPipelineGraph` + Dashboards, 29 Product Patterns + GitLab Duo UI Kit, Objects (Job & Merge Request), Content Standards, and WCAG 2.1 AA contrast & AccessKit compliance.
  - Added the dedicated offline **Pajamas Design System Catalog** secondary window (`⌘K → Pajamas Design System Catalog` or **Preferences → Pajamas Motion & Developer**) with isolated local Reduce Motion simulation and zero mutation of saved repository tabs.
  - Exposed **Light / Dark / macOS Auto** theme mode, **Loading spinner** (`ArcSpinner` default / `Pajamas`), and **Motion & Reduce Motion** (`Follow macOS` default / `Reduce Motion` / `Always Animate`) controls in Preferences.
  - Added `THIRD_PARTY_NOTICES.md` (MIT + SIL OFL-1.1) bundled into both `GitLab for Mac.app/Contents/Resources/` and the standalone CLI `.tar.gz` archive, plus UI-free GitLab REST v4 filter query extensions (`src/gitlab/api_filters.rs`) and unified `push_gl_toast` notifications across all call sites.

## [0.6.1] - 2026-12-03

### Added

- **1:1 GitLab Studio Tag Actions, Delete Modal & Direct Archive Downloads:**
  - Added GitLab Studio right-side controls to each tag row (`24×24` CI status badge, `Create release` / `Edit release`, `50×32` **Download** dropdown, and `32×32` **Delete tag** button) with official GitLab Pajamas SVG icons (`download`, `remove`, `rocket`) and bright `Release:` / rocket styling.
  - Added authenticated archive streaming (`GET /projects/:id/repository/archive.{ext}?sha={tag}`) from the **Download source code** dropdown (`zip`, `tar.gz`, `tar.bz2`, `tar`) directly into `~/Downloads` with filename sanitization and `ArcSpinner` progress feedback.
  - Added 1:1 role-gated **Delete tag** confirmation modals (`Delete tag?` and `Delete protected tag?` requiring exact tag-name confirmation for Maintainer+, disabled for Developer on protected tags, hidden for Reporter/Guest/Archived) calling `DELETE /projects/:id/repository/tags/{enc}` and invalidating caches across tabs.
  - Displayed full unclipped tag messages and Markdown release notes across the tag row width with top-right **Copy** icon buttons.

### Fixed

- **Missing Branches (`main`) in `New tag → Create from` & Ref Pickers:**
  - Paginated `GitLab::branches` up to 10 pages (1,000 branches) with default branch sorted first, and paginated `GitLab::repo_tags` up to 5 pages (500 tags) so repositories with more than 100 alphabetically sorted branches before `main` no longer omit `main`.
  - Added debounced server-side branch and tag search (`?search=<q>&per_page=50`) inside **Tags → New tag → `Create from`** so any branch or tag can be found and selected even in repositories with more than 1,000 refs.
  - Preloaded repository branches alongside tags and pipelines on the **Tags** screen, surfaced branch load errors via tab status instead of dropping them silently, and ensured `RefSwitcher` always retains and prioritizes `default_branch`.

## [0.6.0] - 2026-12-03

### Added

- **1:1 GitLab Studio Blooms & Transparent Chrome Layout:** Added bundled Studio ambient bloom artwork (`bloom-side` `350×600` top-right and `bloom-bottom` `1200×400` bottom-right `-300px`, plus centered ambient bottom bloom on the sign-in screen) with `600ms` CSS `ease-in-out` opacity cross-fades respecting reduced motion and the `>= 992px` breakpoint.
  - **Studio Right Rail & Workspace Panel:** Added the transparent `40px` right utility rail (`studio-right-rail`) beside the `12px`-rounded floating main panel (`#18171D` dark / `#FFFFFF` light on `#050408` / `#ECEBEA` Studio chrome) and a toggleable `300px` floating **Workspace** side panel (`⌘⇧\` or rail toggle button) with live project summary, clickable activity counters, and quick actions that cross-fades `bloom-side` ↔ `bloom-bottom` 1:1 with GitLab Studio.
  - **Seamless Transparent Chrome:** Made the Title Bar, Tab Bar, Super Sidebar (removing redundant right divider), Status Bar, and Login chrome transparent so blooms glow cleanly around panel corners without seams.
- **Bundled GitLab Sans & GitLab Mono Font Options:** Converted and bundled static TrueType faces (`Regular`, `Medium`, `SemiBold`, `Bold`, `Italic`) for both **GitLab Sans** and **GitLab Mono** with full macOS CoreText weight/slant traits, exposed directly in **Preferences → Typography & Scaling** alongside System and JetBrains Mono.
- **Pure-GPUI 3-Ring Rotating Arc Loading Spinner (`ArcSpinner`):** Built a vector GPUI canvas loading spinner with three layered translucent `90°` arcs rotating continuously at `1s` / `2s` / `4s` intervals (with `reduce_motion` support), replacing all 19 default spinners across busy chrome, live CI states, update modals, login, and tag creation.

## [0.5.0] - 2026-12-03

### Added

- **1:1 GitLab Tag Creation UI (`New tag`):** Added full in-app Git tag creation matching GitLab's web UI (`/-/tags/new`) and REST API (`POST /projects/:id/repository/tags`):
  - **Tags Screen & Empty State:** Added the permission-gated primary **`New tag`** button (`Developer+`, non-archived projects, reactive to `TabPermissionsChanged`) on the Tags header and a GitLab-matching empty state (`Repository has no tags yet` with `git tag -a v1.4 -m 'version 1.4'` hint and **`New tag`** CTA).
  - **Inline `New tag` Sub-view & Breadcrumb:** Added the dedicated **`New tag`** view (`... / Tags / New tag` panel breadcrumb with clickable `Tags` return, `new release page` and `lightweight tag.` links, full-width `Tag name` autofocus input with Enter-to-submit, optional 5-row `Message` textarea for annotated vs lightweight tags, dismissible inline danger alert that preserves user drafts on API error, and `Create tag` / `Cancel` controls).
  - **`Create from` Revision Selector with Commit SHA Lookup:** Extended `RefSwitcher` (`RefSwitcherLayout::form_field`) to match GitLab's `280px` monospace dropdown trigger and live **`Commits`** SHA resolution (`GET /projects/:id/repository/commits/:sha` with debounce) alongside searchable Branches and Tags.
  - **Cross-Screen Entry & Cache Sync:** Wired **Project Overview** `+ → New tag` to open the in-app form pre-filled with the active ref, protected in-progress tag drafts from LRU tab eviction, and added `ProjectInvalidation::AFTER_TAG_MUTATION` (`repo: true, pipelines: true`) so tags, repo caches, and ref switchers stay synchronized across tabs.
  - **Tag Validation & Clean API Errors:** Added client-side Git ref validation (`validate_tag_name`) matching GitLab's `Tags::CreateService` rules and JSON error message extraction (`GitLabError::api_message`) for clear inline alerts on `400`/`403`/`429` responses.
- **Mouse Back/Forward Navigation:** Added capture-phase handling for mouse side Back/Forward buttons (`MouseButton::Navigate(Back | Forward)`) and macOS swipe navigation (`Logitech MX Master` / `Magic Mouse`) across the authenticated window, sharing `navigate_history` auth and modal/dialog guards with `⌘[` / `⌘]`.

### Changed

- Updated `pin-project-lite` lockfile entry from yanked `0.2.18` to `0.2.19`.

## [0.4.0] - 2026-12-02

### Added

- **Full GitLab WebSocket Subscription Coverage (21/21 Topics):** Expanded `src/gitlab/realtime/` from 8 to 21 verified Action Cable / GraphQL subscriptions with automatic version gating (`16.7`–`19.6+`) and per-capability `SchemaError` fallback:
  - **Code & Repository Screens:** Added live `ciPipelineStatusesUpdated` WebSocket subscriptions to **Project Overview**, **Repository**, **Commits**, and **Branches** (in-place CI status updates + debounced tree/commit refresh on new pipelines while preserving immutable SHA-keyed file blobs).
  - **MR Detail Metadata, To-Do & 1:1 `"Creating pipeline..."` Widget:** Added `issuableTitleUpdated`, `issuableDescriptionUpdated`, `issuableAssigneesUpdated`, `issuableLabelsUpdated`, `issuableMilestoneUpdated`, `issuableTodoUpdated` (syncing MR To-Do state and topbar To-Do count), and `ciPipelineCreationRequestsUpdated` with a 1:1 GitLab `"Creating pipeline..."` spinner widget while new MR pipelines initialize.
  - **Global User MR Updates:** Added app-level `userMergeRequestUpdated` subscription tied to the active signed-in user to keep topbar/sidebar open MR counts and active project MR lists fresh across screens, tearing down cleanly on offline mode, host switch, add-account, sign-out, or Preferences toggle OFF.
  - **Work Items & Issues Detail:** Added `namespaceWorkItemChanges` (resolving project namespace GID via GraphQL on GitLab ≥ 19.3) for live Work Items list updates and counts, plus `workItemUpdated`, `issuableTodoUpdated`, and `Noteable::NotesChannel` (`issue`) on Issue Detail while preserving unsent comment drafts.
  - **Pipeline Schedules & Live Pipeline Stages:** Added `ciPipelineScheduleStatusUpdated` on **Pipeline Schedules** and `ciStageUpdated` / `ciStageStatusUpdated` (via GraphQL stage ID discovery) on live **Pipeline Detail** views to pick up dynamically spawned and retried jobs immediately.
- **Cross-Screen Invalidation Bus & Stale-While-Revalidate (SWR):**
  - Wired `AppEvent::ProjectInvalidated` (`ProjectInvalidation` presets) across every in-app mutation (MR merge/rebase/close/reopen/approve/edit/assign/todo, pipeline run/retry/cancel/play, issue close, schedule play, todo mark-done, project star) so returning to related screens refreshes immediately without manual reload.
  - Added silent 10-second SWR background revalidation on screen revisit across Overview, Repository, Commits, Branches, Tags, Merge Requests (including `Back to list`), Pipelines, Issues, Releases, Schedules, Runners, and To-Do List.
- **Unified Animated CI Spinners:** Added `render_ci_status_icon` rendering animated spinners for every live CI state (`running`, `pending`, `preparing`, etc.) consistently across Project Overview, Commits, Branches, Merge Requests, and Pipelines.

### Changed

- **Smart Cache Policy:** Mutable repository caches (`trees`, `indexes`, `details`) now expire after a 15-second TTL and evict immediately on project mutations via `RepoCache::invalidate_project`, while immutable content-addressed Git blobs (`blobs` keyed by SHA) and `ImageCache` remain cached.
- **Seamless WebSocket Reuse Across Realtime Screens:** Added a 150ms idle close grace period (`IDLE_CLOSE_GRACE`) in the WebSocket actor so switching directly between realtime screens reuses a single live TLS/WebSocket connection without reconnect churn, while still closing cleanly when leaving to non-realtime screens.
- **Zero-Flicker MR List Revalidation:** Preserved hydrated `head_pipeline` pills on matching `(iid, sha)` rows during background MR list SWR reloads until fresh pipeline hydration completes.

## [0.3.0] - 2026-12-02

### Added

- **Real-time Updates via GitLab Action Cable WebSockets:** Added a single multiplexed `/-/cable` WebSocket hub per active host (`src/gitlab/realtime/`) using a hybrid push-trigger + REST/GraphQL refetch architecture.
  - **Live CI/CD Pipelines & Job Log Flush:** Streams live pipeline and job status updates (`ciPipelineStatusesUpdated`, `ciPipelineStatusUpdated`, `ciJobStatusUpdated` up to 12 concurrent live jobs), suppresses idle background polling when WebSocket Tier 1 is live, and flushes active job log traces cleanly when a job reaches a terminal state.
  - **Live Merge Requests (List & Detail):** Updates head pipeline CI badges on the MR list and streams real-time updates on MR detail for mergeability (`mergeRequestMergeStatusUpdated`), approvals (`mergeRequestApprovalStateUpdated`), reviewers (`mergeRequestReviewersUpdated`), diffs (`mergeRequestDiffGenerated`), discussions (`noteableNotesUpdated`), and live head pipelines with 350ms debounced refreshes.
  - **Draft & Inline Diff Protection:** Background real-time refreshes preserve unsent comment/reply drafts, edit fields, and open inline diff composers (deferring diff reloads until inline comments are closed or submitted).
  - **Automatic Self-Hosted Adaptation (`14.x`–`20.x+`):** Probes `GET /api/v4/version` and adapts both upward and downward across GitLab capability tiers (`>= 18.6`, `17.10–18.5`, `16.7–17.9`, `< 16.7`) with 3×500 circuit-breaking, proxy-block recovery, anti-flap hysteresis, and seamless adaptive polling fallback.
- **Preferences & Diagnostics:** Added **Preferences → Sync & Real-time** with a native macOS `Switch` toggle (default On, preserved across *Reset to defaults*) and opt-in `GITLAB_REALTIME_DEBUG=1` token-scrubbed diagnostics on stderr.

### Changed

- Unified the **Automatic update checks** toggle in **Preferences → Software Updates** to use the same native macOS `Switch` control as **Real-time updates**.

### Security

- Enforced strict WebSocket transport guards (`reqwest-websocket` + `tungstenite` over `rustls`, zero `openssl`/`native-tls`): `wss://` required on non-loopback hosts (loopback `ws://` only with `.no_proxy()`), structural endpoint validation rejecting dot segments/credentials/control characters, `Origin` + `Bearer` handshake headers, no redirect following on WebSocket or `/version` probes, 15s handshake timeout, and bounded frame/message/rate limits.
- Added token scrubbing (`scrub_tokens`) across WebSocket transport and GitLab HTTP error paths to redact active tokens, `Bearer`/`PRIVATE-TOKEN` headers, and GitLab token prefixes (`glpat-`, `gldt-`, `glrt-`, `glcbt-`, `glsoat-`).

## [0.2.1] - 2026-12-01

### Fixed

- **Formatted Update Release Notes:** Rendered release notes inside the in-app **Software Updates** modal with the full Markdown preview engine (`TextView::markdown`, matching Merge Requests and Releases), widened the dialog (`620px`) with a taller scrollable notes pane (`340px`), and stripped redundant rolling-canary boilerplate headers.
- **Accurate Canary Target Version Badge:** Parsed the remote Canary build's actual SemVer (`X.Y.Z-canary.<sha>` from release body or title) instead of reusing the currently installed app version, so upgrades display the real target version (e.g., `v0.1.0 → v0.2.1-canary.<sha>` or `v0.2.0 → v0.2.1-canary.<sha>`).
- **Accurate Rolling Canary Build Date:** Used GitHub's `updated_at` timestamp (falling back to the arm64 asset timestamp) for rolling `canary` releases instead of the frozen initial `published_at` date.

## [0.2.0] - 2026-12-01

### Added

- **Multi-Repo Browser Tabs:** Open and work across multiple GitLab repositories concurrently inside one native GPUI window via a Pajamas-styled browser tab bar below the title bar.
  - **Per-Tab State Preservation:** Switching tabs preserves Merge Request diffs (Unified/Split), unsent MR and Issue comment drafts, CI/CD job log buffers, open repository files, file tree state, Groups Explorer paths, and per-tab Back/Forward history.
  - **Smart Tab Lifecycle:** Opening a repository that already has an open tab focuses that tab instead of duplicating it, auto-closes stray blank launcher tabs, and caps live tab views at 8 with LRU eviction while sparing tabs that have unsent drafts.
  - **Host-Scoped Tab Persistence:** Tabs belong to the active GitLab host. Switching hosts snapshots the previous host's tabs with `owner_user` isolation and atomic `0600` persistence, clears session caches cleanly, and restores tabs on return or restart.
  - **Paused Background Polling:** Hidden tabs pause CI pipeline, job trace, MR pipeline hydration, and mergeability recheck pollers without discarding loaded state, resuming seamlessly on focus.
- **Tab Controls & Navigation:**
  - Browser-standard shortcuts: `⌘T` New Tab, `⌘W` Close Tab, `⌘⇧T` Reopen Closed Tab, `⌘1`–`⌘8` Switch to Tab 1–8, `⌘9` Switch to Last Tab, and `⌃Tab` / `⌃⇧Tab` / `⌘⇧]` / `⌘⇧[` Cycle Tabs.
  - Dedicated **Tabs** group in Command Palette (`⌘K`), middle-click close, right-click tab context menu (`Close tab`, `Close other tabs`, `Close tabs to the right`, `Reopen closed tab`), and an overflow **All tabs** dropdown.
- **Release Notes Automation:** Added `CHANGELOG.md` and automated release-note extraction for both rolling Canary builds and tagged SemVer releases.

### Changed

- Reassigned keyboard shortcuts to match browser tab conventions: `⌘O` Fuzzy Find File (previously `⌘T`) and `⌘⇧D` Toggle Dark/Light Theme (previously `⌘⇧T`).
- Updated `sha2` lockfile entry from yanked `0.11.2` to `0.11.3`.

### Security

- Enforced cross-tab and cross-screen destructive confirmation guards across shell actions and view-owned dialogs, automatically dismissing confirmation dialogs on tab, screen, or host transitions.
- Blocked workspace and tab shortcuts while unauthenticated login or Add Account overlays are active, while preserving live tab views and unsent drafts if Add Account is canceled.
- Ensured removing a saved account permanently clears its stored `host_tabs` entry without resurrection, and host switches clear cached `current_user`, `ImageCache`, and `RepoCache`.

## [0.1.0] - 2026-11-28

### Added

- **GitLab 18 Studio UI Parity:** Dark and light Pajamas Studio shell, floating panels, unified breadcrumbs, native Groups & Subgroups Explorer, 5-column Pipelines table with collapsible Job Log drawer, date-grouped Commits timeline, Branches and Tags overhaul, searchable Git revision dropdown, 2-column Releases cards, MR Changes nested file tree, To-Do snooze and bulk actions, and Work Items detail view.
- **Core GitLab Client & In-App Updater:** Native GPUI macOS client for Repositories, Merge Requests, Issues, Pipelines, Releases, Runners, Schedules, Search, and sandboxed `glab` CLI console, plus Stable/Canary self-updater with SHA-256 and codesign verification.

[0.3.0]: https://github.com/minhpham2309-micheal/gitlab-for-mac/compare/0e93067...canary
[0.2.1]: https://github.com/minhpham2309-micheal/gitlab-for-mac/compare/82e9007...0e93067
[0.2.0]: https://github.com/minhpham2309-micheal/gitlab-for-mac/compare/c034ba7...82e9007
[0.1.0]: https://github.com/minhpham2309-micheal/gitlab-for-mac/commits/c034ba7
