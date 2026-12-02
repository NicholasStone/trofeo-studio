# Offline Agent identification icons

These images identify the corresponding Agent/provider in the LCD widget. Marks remain the property of their respective owners. They are not Trofeo branding or an endorsement.

- Codex light/dark: original PNG resources shipped in the official OpenAI ChatGPT macOS app (`icon-codex-light.png`, `icon-codex-dark-color.png`); [OpenAI design guidelines](https://openai.com/brand/).
- Kimi: official [Kimi Code site](https://www.kimi.com/code) favicon variants, including light/dark marks.
- Claude: official [Claude site icon](https://claude.com/icon.png).
- Cursor: official [Cursor brand site](https://cursor.com/brand), `marketing-static/icon-192x192-light.png`.

Originals are retained under `source/`; 96px PNG copies preserve each mark's appearance for small offline rendering. `sources.json` records exact URLs/locations. The renderer embeds these images; there are no runtime network requests or new dependencies. Unknown/custom providers, including DSH without a supplied official mark, use a neutral terminal badge.
