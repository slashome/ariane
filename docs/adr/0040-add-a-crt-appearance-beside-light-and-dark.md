# ADR-0040 — Add a CRT appearance beside light and dark

- **Status:** Accepted
- **Date:** 2026-12-23
- **Concerns:** the theme of [ADR-0013](0013-define-the-configuration-schema-in-code.md) (amended 2026-10-23); [ADR-0012](0012-serve-the-interface-from-the-binary.md)

## Context

The interface has two independent layers of look. The **theme** — a primary and a secondary color — lives in `settings.toml`, versioned with the content (ADR-0013). The **appearance** — system, light or dark — is a per-browser preference in local storage, switched from the command palette, which sets `data-appearance` and `color-scheme` on the root element.

The owner wants a retro monitor look: an amber monochrome screen. It is a matter of taste for one browser, not of content, so it belongs with the appearance, not with the theme. It must stay a working interface: text readable at WCAG AA (4.5:1), no motion that tires the eye, the "light marks the action" halo of icon buttons kept.

## Decision

> **CRT is a fourth appearance, chosen by hand, never by the system.**

- The appearance is one of `system`, `light`, `dark`, `crt`, stored under `ariane.appearance` as before. `system` resolves to `light` or `dark` only: an operating system has no CRT preference to follow.
- CRT is a dark scheme: `color-scheme: dark`, and the `dark:` variant matches `[data-appearance='crt']` too, so every style written for dark keeps working.
- CRT overrides the palette with amber phosphor on near-black, whatever the theme's two colors: primary, ring, accent and halo are amber. Status colors (blocked, done, waiting…) keep their hues, since they carry meaning.
- The intensity is **light**: a soft text glow (`text-shadow`), thin scanlines and a vignette with rounded screen corners, drawn by `body::before` and `body::after` with `pointer-events: none` so clicks and selection pass through. No flicker, no curvature, no animation.
- Headings and the brand are set in **Press Start 2P** (`@fontsource/press-start-2p`, bundled like Merienda); body text uses the system monospace stack (`ui-monospace, SFMono-Regular, Menlo, monospace`), with no new font.
- Every text pair stays at or above 4.5:1, including under a scanline row and in the darkest corner of the vignette: the overlays' opacities (16 % and 22 %) are part of the decision.

## Consequences

- One more entry in the command palette; nothing changes in `settings.toml`, the API or the CLI.
- The theme's colors are invisible in CRT: a user who picks CRT gives up their primary and secondary until they switch back. The favicon keeps the theme's primary.
- The overlays sit above everything, popovers included; a future overlay with a higher stacking order would escape the scanlines.
- A pixel font is wide: long headings truncate or wrap sooner in CRT than in the other appearances.

## Alternatives considered

### A CRT theme in `settings.toml`

It would reuse the theme layer, but a theme is two colors shared with every machine through the content repository; scanlines, fonts and a forced dark scheme are not colors, and a look for one browser should not be committed for everyone.

### A strong CRT (flicker, curvature, pixel font everywhere)

Closer to an actual monitor, but flicker and moving scanlines tire the eye and fail `prefers-reduced-motion`, curvature distorts hit areas, and a pixel font in body text is hard to read at 14 px. The interface is used for hours; the effect has to stay in the background.

### Let `system` pick CRT on a dark system

`prefers-color-scheme` only says light or dark. Mapping dark to CRT would impose a taste on everyone whose system is dark.

## Revisit if

- Browsers expose a user preference CRT should follow, or the owner wants the theme's colors to tint CRT instead of amber.
- A view needs to be read in full color (a chart whose series are told apart by hue) and the amber palette hides it.
