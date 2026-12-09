"""Check user data after either a legacy-folder migration or a package upgrade."""

import os

DATA_HOME = os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share")
CONFIG_HOME = os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config")
DATA = os.path.join(DATA_HOME, "burmify")
# Written by smoke.sh before the input method starts.
LEARNED_WORD = "ဗမာ"
OWN_WORD = "မောင်"


def read(path):
    try:
        with open(path, encoding="utf-8") as f:
            return f.read()
    except OSError:
        return ""


def run(check):
    if os.environ.get("OLD_USER") == "1":
        check("old data folder moved", os.path.exists(os.path.join(DATA_HOME, "burmese-ime")), False)
        check("old settings folder moved", os.path.exists(os.path.join(CONFIG_HOME, "burmese-ime")), False)
    elif os.environ.get("CHECK_UPGRADE_DATA") != "1":
        return
    check("learned words kept", LEARNED_WORD + "\t" in read(os.path.join(DATA, "user.tsv")), True)
    check("own words kept", OWN_WORD in read(os.path.join(DATA, "custom.tsv")), True)
    check("settings kept", "page_size = 7" in read(os.path.join(CONFIG_HOME, "burmify", "settings.toml")), True)
