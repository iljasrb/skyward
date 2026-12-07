#!/usr/bin/env python3
"""Regenerate the r8q font from MiSans and the shared recovery texts."""

from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont


root = Path(__file__).resolve().parents[1]
ui = root / "crates/skyward-ui"
fonts = root / "resources/fonts"
output = fonts / "MiSansVF-r8q.ttf"

# Preserve everyday Latin and Cyrillic text as well as every character
# used in the recovery's catalogs and its handwritten UI strings.
characters = set(range(0x20, 0x250))
characters.update(range(0x300, 0x530))
characters.update(range(0x1E00, 0x1F00))
characters.update(range(0x2000, 0x2070))
for path in (*ui.glob("locales/*.toml"), *ui.glob("src/**/*.rs"), root / "devices/r8q.toml"):
    characters.update(map(ord, path.read_text(encoding="utf-8")))

options = subset.Options()
options.name_IDs = ["*"]
options.name_languages = ["*"]
font = TTFont(fonts / "MiSansVF.ttf", recalcTimestamp=False)
subsetter = subset.Subsetter(options)
subsetter.populate(unicodes=characters)
subsetter.subset(font)

temporary = output.with_suffix(".tmp")
font.save(temporary)
temporary.replace(output)
