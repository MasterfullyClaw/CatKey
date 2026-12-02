# README and website pictures

Made from the app itself (the test page in `src/` with its mock backend), framed with a headline:

1. `python3 -m http.server 8765 --directory src` and `python3 -m http.server 8767 --directory scripts/screens`
   (copy `src/assets/fonts/{geist,geist-mono,fredoka}.woff2` next to `frame.html`, and put the raw shots in `scripts/screens/raw/`).
2. Take a 1280×800 (2×) shot of each section, then open `frame.html?i=<name>&t=<title>&s=<line>` at 1600×1080 and save it.
3. Save as JPEG (quality 86) in `docs/screens/`. Redo this with every release.
