"""Checks shared by ibus-smoke.py and fcitx5-smoke.py after an upgrade from an
older release (smoke.sh with UPGRADE_FROM): smoke.sh left learned words, an
own word and settings in the folders older versions used, and the upgraded
input method must have moved them to the new ones."""

import os

DATA_HOME = os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share")
CONFIG_HOME = os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config")
DATA = os.path.join(DATA_HOME, "burmify")
# Written by smoke.sh before the upgrade.
LEARNED_WORD = "ဗမာ"
OWN_WORD = "မောင်"


def read(path):
    try:
        with open(path, encoding="utf-8") as f:
            return f.read()
    except OSError:
        return ""


def run(check):
    if not os.environ.get("UPGRADE_FROM"):
        return
    check("old data folder moved", os.path.exists(os.path.join(DATA_HOME, "burmese-ime")), False)
    check("old settings folder moved", os.path.exists(os.path.join(CONFIG_HOME, "burmese-ime")), False)
    check("learned words kept", LEARNED_WORD + "\t" in read(os.path.join(DATA, "user.tsv")), True)
    check("own words kept", OWN_WORD in read(os.path.join(DATA, "custom.tsv")), True)
    check("settings kept", "page_size = 7" in read(os.path.join(CONFIG_HOME, "burmify", "settings.toml")), True)
