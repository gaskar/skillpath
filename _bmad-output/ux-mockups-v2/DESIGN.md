---
name: skillpath
description: Desktop-first, responsive differences-course UI with an agentic Tutor panel. shadcn/ui tokens and component anatomy rendered as plain HTML by axum + askama, styled with Tailwind utilities compiled by the Tailwind standalone CLI. Light and dark.
status: final
updated: 2026-12-08
supersedes: ../ux-mockups/DESIGN.md (v1, mobile-first; kept unchanged)
colors:
  # shadcn/ui variables, HSL triplets used as hsl(var(--x)). Neutral base = shadcn zinc.
  background: '0 0% 100%'
  foreground: '240 10% 3.9%'
  card: '0 0% 100%'
  card-foreground: '240 10% 3.9%'
  popover: '0 0% 100%'
  popover-foreground: '240 10% 3.9%'
  primary: '16 74% 41%'          # iron-oxide, carried over from v1 (#B4441B)
  primary-foreground: '0 0% 100%'
  secondary: '240 4.8% 95.9%'
  secondary-foreground: '240 5.9% 10%'
  muted: '240 4.8% 95.9%'
  muted-foreground: '240 3.8% 42%'
  accent: '240 4.8% 95.9%'
  accent-foreground: '240 5.9% 10%'
  destructive: '0 72% 45%'
  destructive-foreground: '0 0% 100%'
  border: '240 5.9% 90%'
  input: '240 5.9% 88%'
  ring: '16 74% 41%'
  # skillpath extensions (not in stock shadcn)
  success: '152 52% 29%'         # Transfers, correct, inserted, kept progress
  success-muted: '146 45% 93%'
  warning: '38 100% 27%'         # False friend, agent degraded, pending review, pending proposal
  warning-muted: '43 89% 92%'
  info: '221 69% 45%'            # New ground
  info-muted: '220 78% 95%'
  sidebar: '240 4.8% 97.5%'
  sidebar-foreground: '240 5.3% 26%'
  sidebar-accent: '240 4.8% 93%'
  sidebar-border: '240 5.9% 90%'
  code: '240 4.8% 96.5%'
  background-dark: '240 10% 3.9%'
  foreground-dark: '0 0% 98%'
  card-dark: '240 7% 6%'
  popover-dark: '240 7% 7%'
  primary-dark: '18 82% 65%'
  primary-foreground-dark: '240 10% 6%'
  secondary-dark: '240 3.7% 15.9%'
  muted-dark: '240 3.7% 15.9%'
  muted-foreground-dark: '240 5% 66%'
  accent-dark: '240 3.7% 15.9%'
  destructive-dark: '0 80% 66%'
  border-dark: '240 3.7% 17%'
  input-dark: '240 3.7% 20%'
  ring-dark: '18 82% 65%'
  success-dark: '145 50% 62%'
  success-muted-dark: '145 35% 13%'
  warning-dark: '43 74% 57%'
  warning-muted-dark: '43 55% 12%'
  info-dark: '218 100% 77%'
  info-muted-dark: '220 42% 17%'
  sidebar-dark: '240 6% 5.5%'
  sidebar-accent-dark: '240 3.7% 14%'
  code-dark: '240 5% 9%'
typography:
  sans: 'ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif'
  mono: 'ui-monospace, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace'
  page-title: { size: 1.5rem, weight: 600, tracking: -0.025em }
  card-title: { size: 1.25rem, weight: 600 }
  body: { size: 0.875rem, lineHeight: 1.625 }
  meta: { size: 11px }
rounded:
  radius: 0.5rem                 # --radius; sm = radius-4px, md = radius-2px, lg = radius, xl = radius+4px
spacing:
  tailwind-scale: 0.25rem
  sidebar: 240px
  tutor-panel: 400px
  main-max: 48rem                # max-w-3xl; 64rem for map, galleries
layout:
  desktop: 'grid 240px | 1fr | 400px at >= 1280px (xl)'
  laptop: 'grid 240px | 1fr at >= 1024px (lg); Tutor becomes a right Sheet'
  phone: 'single column; sidebar and Tutor become Sheets'
---

## Brand & Style

Stock shadcn/ui, zinc neutrals, one brand colour. The iron-oxide primary from v1 survives as `--primary` and `--ring`; everything else is shadcn default so the app reads as a familiar developer tool in the demo video. No illustrations, no emojis, no icon fonts. Icons are inline SVG paths in the lucide style (2px stroke, 24 grid), drawn in the askama `_icon.html` macro.

## Colors

- `primary` marks the one main action per view, the current step, the Tutor (avatar, context chip, pending proposal border) and the `agent` source badge. Never a status colour.
- `success` / `warning` / `info` carry GapKind (Transfers / False friend / New) and are reused for status: correct and inserted (`success`), degraded and pending (`warning`). `destructive` is for wrong answers, dropped steps and send failures.
- Every coloured signal also prints a word or sign (`Transfers`, `+`, `Pending`, `source: graph`).
- Dark mode: the real app follows `prefers-color-scheme`; an optional cookie sets `class="dark"` on `<html>` server-side. Mockups force a theme with `#light` / `#dark`.

## Typography

System sans and mono stacks, no web fonts (zero external requests). Body copy is `text-sm`; metadata (`source:`, tool rows, timestamps, node ids) is 11px mono or sans. One `text-2xl font-semibold tracking-tight` page title per view.

## Layout & Spacing

- 1440 x 900 (demo recording): sidebar 240px, main column about 800px (content `max-w-3xl`), Tutor panel 400px, sticky full height with its own scroll.
- 1024 to 1279px: the Tutor panel becomes a right `Sheet` opened by the "Tutor" button in the top bar (the mockups stack it under main for review).
- Below 1024px: sidebar becomes a left `Sheet` (menu button), the Tutor becomes a bottom `Sheet` opened from a docked "Ask the Tutor about step N" bar. No bottom tab bar. See [09-phone](mockups/09-phone.html).

## Elevation & Depth

shadcn defaults: `shadow-sm` on cards, `shadow-lg` on toasts, `shadow-xl` on the command dialog. Hierarchy comes from borders and the single primary border on the next-step card and pending proposals.

## Shapes

`--radius: 0.5rem`. Cards `rounded-xl`, buttons and inputs `rounded-md`, badges `rounded-md` (kind badges `rounded-full`), source badges and node chips `rounded-sm` so they read as code.

## Components

shadcn anatomy rendered as plain HTML. Each row is one askama partial or macro (`templates/ui/`), so the utility strings live in one place.

| shadcn component | Where | askama partial / macro | Notes |
|---|---|---|---|
| Sidebar | shell | `base.html` + `ui/sidebar.html` | Profile switcher (Avatar), nav with `aria-current`, path progress card, agent status card with `AGENT_FAULT`. |
| Sheet | phone nav, Tutor below xl | `ui/sheet.html` | Without JS: `<details>` or a `#tutor` anchor; with htmx: toggled class. |
| Breadcrumb | top bar | `ui/topbar.html` | |
| Button | everywhere | `ui/button.html` macro `button(label, variant, size, href)` | Variants default, secondary, outline, ghost, destructive, link; sizes default, sm, xs, icon. |
| Badge | kinds, states | `ui/badge.html`, `_kind.html` | Kind badge prints `Transfers` / `False friend` / `New`. |
| Source badge (custom) | every generated block | `_source.html` | `source: graph` neutral, `agent` primary outline, `cache` dashed + amber `stale - from path vN, age`. |
| Card | all screens | `ui/card.html` | |
| Tabs | map/list, kind filter, goal kind, step detail | `ui/tabs.html` | Links (`?tab=`) not JS tabs. |
| Progress | sidebar, dashboard | `ui/progress.html` | `role="progressbar"` with numbers in `aria-label`. |
| Table | profile skills, gaps | `ui/table.html` | Scrolls horizontally on phones. |
| Toggle group | skill level 1-5 | `ui/level.html` | Radio inputs. |
| Input, Textarea, Select | forms, composer | `ui/field.html` | Error: `border-destructive` + message under field, `aria-invalid`. |
| Alert | degraded states | `_banner.html` | `role="status"`; warning, info, success, destructive. |
| Toast (Sonner) | after a version is created | `_toast.html` | Server flash rendered bottom right, auto-dismiss only with htmx. |
| Dialog + Command | Cmd K | `palette.html` | Also a normal page at `/palette?q=`. |
| Tooltip | path map nodes | `ui/tooltip.html` | `title` fallback; CSS `:hover`/`:focus` bubble. |
| Separator, Avatar, ScrollArea, Kbd | various | `ui/misc.html` | |
| Tutor panel (custom) | right column | `tutor/panel.html` | Header, thread `<ol id="thread">`, composer. |
| Message kinds (custom) | thread | `tutor/msg_user.html`, `msg_agent.html`, `tool_rows.html`, `proposal.html`, `quiz.html`, `explain.html`, `version_event.html` | One partial per `ThreadItem` enum variant. |
| Context chip (custom) | composer, user messages | `tutor/context_chip.html` | Primary-tinted, removable, carries node id. |
| Node chip (custom) | citations, tables | `_node.html` | Dashed mono chip, links to the step or gap. |
| Diff rows (custom) | proposals, version diff | `_diff.html` | Mono sign column `=`, `+`, `-`, `~`. |
| Path map (custom) | `/path` | `path/map.html` | Server computes node x/y from topological depth; SVG edges; inline `style` positions are expected. |

## Tailwind build

Tailwind standalone CLI (no Node) scans `templates/**/*.html` and writes `static/app.css`; `tailwind.config.js` maps colours to `hsl(var(--x) / <alpha-value>)` exactly as shadcn does. The mockups inline hand-compiled equivalents of only the classes they use, plus the token block and a tiny base layer. When porting, drop the `mock-only` rules and set `--mockbar: 0px`.

## Do's and Don'ts

- Do keep one primary button per view (Accept is the primary inside a pending proposal).
- Do label every generated block with a source badge, including graph fallbacks.
- Don't style agent output as more trusted than graph output.
- Don't use emojis, icon fonts, web fonts, CDNs or images.
- Don't put a chat box anywhere except the Tutor panel and the command menu; other entry points ("Ask about this step", "I already know this", "Explain in my terms") pre-fill the Tutor with context.
