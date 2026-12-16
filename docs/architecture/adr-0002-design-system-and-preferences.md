# ADR-0002 — Design system, appearance and preferences

- **Status:** Accepted (Phase 1)
- **Date:** 2026-12-16

## Brand verification

I checked `docs/brand/Voxlumeo_Brand_Guidelines.pdf` (v1.0) and `docs/brand/assets/design-tokens.json`. They match AGENTS.md:

| Token | Hex | Use |
| --- | --- | --- |
| Midnight Ink | `#14182B` | Primary text, dark surfaces |
| Signal Violet | `#5947D7` | Primary actions, brand accents |
| Lume Mint | `#B7F4D1` | Discovery / match highlight (always with ink text) |
| Soft Paper | `#F5F4FB` | Light background |
| White | `#FFFFFF` | Reading surfaces, reverse text |
| Slate | `#596174` | Secondary text |
| Border / Dark surface | `#DEDFE8` / `#252A40` | From `design-tokens.json` |

The typefaces are Lato (UI/display) and Noto Serif (reading). Brand radii are 16 (button) and 20 (card). Spacing is on a 4 px scale. The guidelines say the identity is **proposed and not trademark-cleared**; the About section says so.

## Decisions

1. **Semantic tokens.** `src/styles/tokens.css` is the only place raw colours live. There is a light set (`:root`) and a dark set (`.dark`), plus an always-dark "stage" surface for the program monitor and hero card. Tailwind v4 maps them to utilities in `globals.css`, for example `bg-surface`, `text-fg-muted` and `bg-accent`. Components never use brand hex values.
2. **Accessibility is enforced by test.** `src/core/theme/tokens.test.ts` parses `tokens.css` and asserts WCAG AA (4.5:1) for every text/background pair the UI uses, in both themes. It also checks that the brand values are unchanged. Guideline rules followed: no mint text on white, ink on mint, white on violet. On-air uses a red (`#C8263C`) that is always paired with a text label.
3. **Fonts are bundled locally.** I use the Lato and Noto Serif `.woff2` files (latin and latin-ext) from Fontsource 5.3.1, under SIL OFL 1.1 (licence copied next to the files in `public/fonts/`). Plain `@font-face` in `src/styles/fonts.css` means no network requests and only one copy in the build. Lato has no 800 weight, so the 800 "display" weight resolves to Lato Black (900).
4. **Logos.** The official SVGs are copied unmodified to `public/brand/`. Primary or reverse is chosen with CSS (`dark:`), so the right mark paints before hydration. Minimum sizes (lockup 120 px, symbol 24 px) are enforced in `Logo.tsx`.
5. **Layout modes.** `<html data-layout="auto|desktop|mobile">` drives a Tailwind custom variant, `wide:`. `desktop` always uses it, `mobile` never does, and `auto` uses it from 64rem up. The visuals are pure CSS, so the first paint is correct. `useWideLayout()` exists only for semantics, such as tab roles.
   - **`wide:` decides the shell chrome only** (sidebar vs bottom tabs). Multi-column *page* layouts use container queries (`@container` on `<main>`, `@2xl:` etc.), so they follow the width actually available. Forcing Desktop on a narrow window must never cause overflow.
   - **`rail:`** (Desktop forced below 48rem) collapses the sidebar to an icon rail. Links keep their accessible names and tooltips.
   - `.vx-scope-light` / `.vx-scope-dark` re-declare a theme's tokens on a subtree, used by the Settings theme preview cards.
6. **Preferences.**
   - What is stored:
     - **Display preferences:** layout, text scale, motion, and whether the welcome card was dismissed. Key: `voxlumeo.preferences`. The data is versioned, Zod-validated, size-capped and repaired field by field.
     - **Theme:** stored by `next-themes` under `voxlumeo.theme`.
   - How it is applied: an inline boot script applies the whitelisted attributes before first paint.
   - What is never stored: activity, history, transcripts or recognition results.
   - Native settings are not stored here. They will live in a native preferences file owned by the services that need them.
7. **Motion.** The default follows `prefers-reduced-motion`. "Reduce motion" forces it off. The operator flow uses no heavy transitions.
8. **Audience styling is separate.** Operator theme tokens are never used for audience, projector or overlay output. Phase 3 defines a separate overlay style contract (transparent by default).

## Component inventory (src/core/components)

`Button`/`IconButton`: the `live` variant is reserved for audience-changing actions. Other components:

- `Badge`: status, always text plus an optional dot or icon
- `Panel`: a labelled region
- `EmptyState`, `Notice`: inline and non-modal
- `SegmentedControl`: radiogroup with roving focus
- `ChoiceCards`: visual radiogroup (theme/text-size previews) with roving focus
- `SettingGroup`/`SettingRow`: grouped settings rows that stack in narrow containers
- `Select`, `TextField`, `Slider` (`FormControls.tsx`): native controls with brand styling
- `LevelMeter`: segmented input meter (`role=meter`)
- `MasterDetail`: list beside detail (wide) or list → detail with focus management (narrow); selection via `useHashSelection`
- `TabList`/`TabPanel`: WAI-ARIA tabs
- `Switch`
- `Kbd`
- `Logo`
- `PageHeader`
- `PlannedWorkspace`: an honest "not in this build yet" placeholder; never fake data
