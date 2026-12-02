# Offline color palettes

`palettes.json` is shared by Rust and Vue. No runtime requests are made.

Terminal schemes were downloaded on 2026-12-01 from [terminalcolors.com](https://terminalcolors.com/), using the `source`/`discovery_source` URLs recorded per scheme. `source/*.terminalcolors.ghostty` preserves those downloads. The foreground, background, accent and ANSI palette use the source hex values. Card/muted/track surfaces are derived mixes; gradient endpoints and alert colors use the scheme's ANSI colors.

Dracula, Catppuccin Mocha/Latte and Rosé Pine are reconciled with their official Ghostty ports, whose files are also preserved as `source/*.ghostty`. In particular, Rosé Pine uses the official `#191724` base rather than terminalcolors' `#1f1d2e` surface. Catppuccin uses the official port's current bright colors. Other schemes retain the named terminalcolors download variant, including GitHub's current dark/light terminal palettes.

Official references: [Dracula](https://github.com/dracula/ghostty), [Catppuccin](https://github.com/catppuccin/ghostty), [Rosé Pine](https://github.com/rose-pine/ghostty), [Gruvbox](https://github.com/morhetz/gruvbox), [Nord](https://www.nordtheme.com/docs/colors-and-palettes), [Solarized](https://ethanschoonover.com/solarized/), [Tokyo Night](https://github.com/folke/tokyonight.nvim), [One Dark](https://github.com/joshdick/onedark.vim), [Everforest](https://github.com/sainnhe/everforest), [GitHub](https://github.com/primer/github-vscode-theme).

The macOS-inspired light/dark colors are Trofeo presets, not an Apple asset. Metro derives solid tile surfaces from each scheme's palette and chooses contrasting text, while keeping geometry unchanged.

Maintainer refresh: `python3 scripts/import_terminal_palettes.py` (requires network and curl). It is not part of build/startup.
