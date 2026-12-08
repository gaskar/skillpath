---
name: skillpath
description: Calm, text-first differences course UI for developers. Server-rendered, mobile-first, light and dark.
status: final
updated: 2026-12-08
colors:
  bg: '#FAF8F5'
  surface: '#FFFFFF'
  surface-2: '#F2EEE9'
  border: '#E4DED6'
  ink: '#1C1917'
  ink-2: '#5C554D'
  ink-3: '#8A8279'
  accent: '#B4441B'
  accent-ink: '#FFFFFF'
  accent-soft: '#FBE9E1'
  focus: '#2457C5'
  transfers: '#23704A'
  transfers-soft: '#E3F3EA'
  false-friend: '#8A5A00'
  false-friend-soft: '#FCF1D6'
  new: '#2457C5'
  new-soft: '#E4ECFB'
  ok: '#23704A'
  warn: '#8A5A00'
  warn-soft: '#FCF1D6'
  bad: '#B42318'
  bad-soft: '#FDE7E5'
  bg-dark: '#141210'
  surface-dark: '#1E1B18'
  surface-2-dark: '#28241F'
  border-dark: '#3A342D'
  ink-dark: '#EDE7E1'
  ink-2-dark: '#B5ADA4'
  ink-3-dark: '#8A8279'
  accent-dark: '#F08A5D'
  accent-ink-dark: '#1C1917'
  accent-soft-dark: '#3A2419'
  focus-dark: '#8AB4FF'
  transfers-dark: '#6FCF97'
  transfers-soft-dark: '#17301F'
  false-friend-dark: '#E3B341'
  false-friend-soft-dark: '#33290F'
  new-dark: '#8AB4FF'
  new-soft-dark: '#1A2740'
  ok-dark: '#6FCF97'
  warn-dark: '#E3B341'
  warn-soft-dark: '#33290F'
  bad-dark: '#F97066'
  bad-soft-dark: '#3D1A17'
typography:
  body:
    fontFamily: 'system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif'
    fontSize: 16px
    lineHeight: 1.5
  title:
    fontSize: 1.5rem
    fontWeight: 700
    lineHeight: 1.25
  section:
    fontSize: 1.125rem
    fontWeight: 700
  eyebrow:
    fontSize: 0.75rem
    fontWeight: 700
    letterSpacing: 0.06em
  code:
    fontFamily: 'ui-monospace, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace'
    fontSize: 0.875em
  headstart:
    fontSize: 2rem
    fontWeight: 800
rounded:
  sm: 4px
  md: 8px
  lg: 12px
  full: 9999px
spacing:
  '1': 4px
  '2': 8px
  '3': 12px
  '4': 16px
  '5': 24px
  column-max: 34rem
  tap-min: 44px
components:
  button-primary: { background: '{colors.accent}', text: '{colors.accent-ink}', height: '{spacing.tap-min}', rounded: 10px }
  card: { background: '{colors.surface}', border: '{colors.border}', rounded: '{rounded.lg}', padding: '{spacing.4}' }
  kind-transfers: { text: '{colors.transfers}', background: '{colors.transfers-soft}', rounded: '{rounded.full}' }
  kind-false-friend: { text: '{colors.false-friend}', background: '{colors.false-friend-soft}', rounded: '{rounded.full}' }
  kind-new: { text: '{colors.new}', background: '{colors.new-soft}', rounded: '{rounded.full}' }
  source-badge: { fontFamily: '{typography.code.fontFamily}', border: '{colors.border}', rounded: '{rounded.sm}' }
  banner-warn: { background: '{colors.warn-soft}', border: '{colors.warn}', rounded: '{rounded.md}' }
---

## Brand & Style

A quiet reading tool for working developers. Text first, code in monospace, one warm accent. The accent is an iron-oxide orange: a nod to the target stack without copying any project logo. No illustrations, no icons, no emojis, no streaks.

## Colors

- `{colors.accent}` marks the one primary action per screen, the current tab, the next step and agent-written content. It is never a status colour.
- GapKind tags use their own hues: `{colors.transfers}` (green), `{colors.false-friend}` (amber), `{colors.new}` (blue). Each tag always prints its word, so colour is never the only signal.
- `{colors.ok}` / `{colors.bad}` serve grading verdicts and the version diff (`+` inserted, `-` dropped). `{colors.warn}` serves agent degradation and "pending review".
- Dark values use the `-dark` suffix. The CSS maps both sets to the same custom properties (`--accent`, `--ink` ...) under `prefers-color-scheme`.

## Typography

System font stack only, no web fonts. Code, graph node ids and source badges use the system monospace stack. One `{typography.title}` per page.

## Layout & Spacing

Single column, max width `{spacing.column-max}`, 16px side margin. Bottom tab bar (Next, Path, Gaps, Profile) on phones; it becomes a static bar under the header at 48rem and wider. Every tap target is at least `{spacing.tap-min}` tall.

## Elevation & Depth

Flat. Cards separate by a 1px `{colors.border}`, not shadows. The next-step card alone gets an accent border.

## Shapes

`{rounded.lg}` cards, `{rounded.md}` inputs and banners, `{rounded.full}` tags and chips, `{rounded.sm}` source badges (they read as code).

## Components

| Component | Spec |
|---|---|
| App header | Brand wordmark `skill` + accented `path`, profile name, agent chip (`Agent on` green dot, `Agent offline` amber outline, `Offline mode` grey). |
| Tab bar | 4 equal tabs, 52px tall, active tab: accent text plus 3px accent top rule, `aria-current="page"`. |
| Head start | Eyebrow, `{typography.headstart}` count `6 of 17`, one muted line. Always above gaps. |
| Progress bar | 8px track, accent fill, `role="img"` with `aria-label="3 of 11 steps done"`. |
| Kind tag | Pill: `Transfers`, `False friend`, `New`. |
| Source badge | Mono, prefixed `source:`; `graph` neutral, `agent` accent outline, `cache` dashed outline plus amber `stale` text. |
| Note block | Left rule. `You know` neutral rule, `What differs` accent rule, agent note accent-soft fill, cached note dashed rule on surface-2. |
| Banner | Left 4px rule. `warn` for agent offline, `info` for offline mode, `ok` for saved / carried over. |
| Step row | Number circle (done: filled ok; next: accent ring; skipped: dashed, `-`), state word, kind tag, source badge, title; `<details>` reveals anchor, difference, check. |
| Diff row | Mono sign column `=`, `+`, `-`; inserted on ok-soft, dropped on bad-soft with strike-through. |
| Choice | Full-width radio card, 52px min; result marks `right` (ok) and `wrong` (bad) and adds "(your answer)". |
| Segmented control | Radio inputs styled as a joined bar for level 1-5 and goal kind. Pure CSS. |

## Do's and Don'ts

- Do print a word next to every coloured signal (kind, verdict, diff sign, source).
- Do keep one primary button per view.
- Don't use emojis, icon fonts, external fonts, CDNs or images.
- Don't style agent output to look more trusted than graph output: the badge says where it came from, nothing more.
