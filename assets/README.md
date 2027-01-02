# Logo

The logo of `cortex`. It follows [Labby's design
system](https://github.com/dinglebear-ai/labby/blob/main/docs/DESIGN.md), which
all Dinglebear servers share.

| File | Use |
|---|---|
| `brand/icon.svg` | The logo on its navy tile, the source of the other sizes. The web page has a copy in `web/app/index.html` |
| `brand/icon-512.png`, `icon-256.png`, `icon-64.png` | App stores, MCP apps and small places |
| `brand/banner.png` | The top of the README, drawn at 2x |
| `.github/social-preview.png` | GitHub's link preview. Upload it by hand under **Settings > General > Social preview** |

It shows the lines of a log, and an exclamation mark beside the one that
matters. Like every logo in the family it is drawn in white (`#eaf6fc`), blue
(`#29b6f6`) and one pink dot (`#f9a8c4`) on navy (`#0f2a3d`). The lines are 10
wide with round ends on a 64-unit box, and the dot has a radius of 7.5.

Keep the colors in every theme, and don't turn, outline or shade it. The name
beside it is set in Manrope 800 at `-0.042em`.

MCP apps load `icon-512.png` and `icon.svg` from the `main` branch, because
`src/mcp/icons.rs` and `server.json` link to them. Don't rename or remove them
while a release still uses them.
