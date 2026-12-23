# Display settings

Settings › Display chooses the appearance of this browser and the theme saved in `settings.toml`, versioned with the content so it looks the same on every machine. The two other pages of the Settings section, in the System zone of the sidebar, are [Calendar](calendar.md), your personal work calendar, and [Node](node-settings.md), what a node declares and inherits.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/settings-dark.webp">
  <img alt="Settings › Display: the appearance, the theme presets and a live preview" src="../images/settings-light.webp">
</picture>

## What it shows

- **Appearance**, first: System, Light, Dark or CRT, the current one marked. It is kept in this browser, not in `settings.toml`.
- **Theme**, below: the **presets**, the current one marked, and a last **Custom** option. Custom reveals a **primary** color (buttons, links, focus rings, the logo and favicon) and a **secondary** one (the accent: the active menu entry, the halo behind icon buttons); it is selected on its own when the saved colors match no preset.
- A **preview** panel showing a button, a link, an icon button and a menu entry in the colors being edited.
- A warning when the primary color is too light to stand out on a light background (contrast under 3:1).
- Under CRT, the Theme section is greyed out: CRT draws in amber whatever the theme.

<picture>
  <img alt="Settings › Display in the CRT appearance: the theme greyed out, with its note" src="../images/settings-crt.webp">
</picture>

## What you can do

- Click an appearance: it applies at once, without saving, exactly like the appearance commands of the command palette; both show the same choice.
- Click a preset, or Custom and edit the colors; the whole interface **previews** the change live, before it is saved.
- **Save** the theme to `settings.toml`, or **Cancel** to drop the draft.
- Reset both colors to the **default** with one click.

Dashboard pins — the nodes pinned to the dashboard and their order — live in the same `settings.toml`, but are edited from the [Dashboard](dashboard.md) page itself, not from here.

**Appearance** — system, light, dark or CRT — is not part of `settings.toml`: it is a per-browser preference, kept in local storage and switched from this page or the command palette, never committed or shared across machines. *System* follows the operating system between light and dark, never CRT. *CRT* is an amber monochrome screen: a near-black background, amber text with a soft glow, thin scanlines, a pixel font for headings ([ADR-0040](../adr/0040-add-a-crt-appearance-beside-light-and-dark.md)).

`settings.toml` (versioned with the content, this page and the dashboard pins) is distinct from `config.toml` (per machine, never versioned: where the content repository lives, the server's port and host, the proxy's port) — see [ADR-0013](../adr/0013-define-the-configuration-schema-in-code.md).

## From the command line

```sh
ariane settings                              # print the current theme and dashboard pins
ariane settings set theme.primary '#2563eb'
ariane settings set theme.secondary '#f59e0b'
ariane settings set dashboard.pinned 'hermes/express, delphi/oracle-api'
ariane settings --json
```

`config.toml`, the machine's own file, is read and written separately:

```sh
ariane config init --repo ~/ariane-content   # create it, pointing at the content repository
ariane config get server.port
ariane config set server.port 27317
ariane config example                 # the commented example generated from the schema
```

## See also

- [Repository](repository.md) — saving the theme or the pins leaves `settings.toml` to commit there.
- [Dashboard](dashboard.md) — where the pinned nodes themselves are chosen and ordered.
- [Calendar](calendar.md), [Node settings](node-settings.md) — the other two pages of the Settings section.
- [Health](health.md) — a `config.toml` or `settings.toml` out of date with the schema is a finding doctor reports.
- [ADR-0013](../adr/0013-define-the-configuration-schema-in-code.md) — why the two files are split by what they follow, and how each is migrated.
