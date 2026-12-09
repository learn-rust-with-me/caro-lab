# SEAF Studio — DESIGN

## Direction
A native desktop evidence console for developers. Information hierarchy and
safety outrank visual novelty. Reuse the existing Caro design-system crate and
Iced 0.13 theme. Dark default; switch to light. Technical English labels,
no decorative animation, no invented runtime metrics. The visible title and
report provenance are explicit; colors do not convey status alone.

Reference: UI/UX Pro Max public quick-reference (accessibility, predictable
navigation, spacing, target size, error feedback):
https://github.com/nextlevelbuilder/ui-ux-pro-max-skill/blob/main/src/ui-ux-pro-max/templates/base/quick-reference.md
The external skill/script is not installed or executed. Adapt its published
guidelines to native Iced rather than claiming web/mobile conformance.

## Layout
1320×860 initial; 1000×650 minimum. Persistent 208-unit sidebar, main content
scroll, visible import controls and trust warning. 44-unit action height;
4/8/12/16 spacing scale. Code previews are stacked and numbered to preserve
reading width. Long content is bounded and visibly truncated. No automatic
navigation to paths contained in reports.

## Tokens
design-tokens.json documents shared theme colors and local design constants
in src/design.rs. Theme and reusable controls come from iced-design-framework.
Light uses Iced's built-in palette. No runtime token editor in this release.

## States
Empty catalog (no synthetic data), reading (import/clear disabled), rejected
import (retain previous reports), imported (explicit unverified trust label),
selected detail, paginated history, review required. No execution or approve
button. Technical labels are English; full localization is future work.

## Visual acceptance still required
Run Windows/Linux GUI at 1000×650, 1320×860 and 150% display scaling; verify
keyboard traversal/focus, light/dark contrast, scroll, long Unicode/source
lines and empty/error/loading states. Target WCAG 2.2 AA where applicable,
but no compliance claim without actual visual and accessibility testing.
