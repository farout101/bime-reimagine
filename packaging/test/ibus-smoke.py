#!/usr/bin/python3
"""End-to-end check of the installed IBus input method (CI runs it after
installing the .deb / .rpm on a clean system; see packaging/test/smoke.sh).

Talks to a running ibus-daemon like an app would: creates an input context,
selects Burmese (Burmify), sends key presses and checks the committed text.
"""

import sys

import gi

gi.require_version("IBus", "1.0")
from gi.repository import GLib, IBus  # noqa: E402

IBus.init()
bus = IBus.Bus()
loop = GLib.MainLoop()


def pump(ms=300):
    GLib.timeout_add(ms, loop.quit)
    loop.run()


for _ in range(50):
    if bus.is_connected():
        break
    pump(100)
assert bus.is_connected(), "can't connect to ibus-daemon"

names = [e.get_name() for e in bus.list_engines()]
assert "burmify" in names, f"engine not registered; have {names[:10]}…"
# The engine of versions before 0.2.0 is gone: one Burmify keyboard, no duplicate.
assert "burmese-phonetic" not in names, "the old burmese-phonetic engine is still registered"

# Select the engine the way desktops do (GNOME sets the global engine). Newer IBus
# (1.5.35, Fedora) ignores per-context engine requests from ordinary clients.
assert bus.set_global_engine("burmify"), "can't select the engine"
pump(1500)  # the engine process starts and loads its dictionary
ic = bus.create_input_context("burmify-smoke")
ic.set_capabilities(IBus.Capabilite.PREEDIT_TEXT | IBus.Capabilite.FOCUS)
committed = []
preedit = []
ic.connect("commit-text", lambda _ic, text: committed.append(text.get_text()))
ic.connect("update-preedit-text", lambda _ic, text, _pos, _vis: preedit.append(text.get_text()))
ic.focus_in()
pump(500)
engine = ic.get_engine()
assert engine and engine.get_name() == "burmify", f"active engine: {engine and engine.get_name()}"


def key(keyval):
    ic.process_key_event(keyval, 0, 0)
    ic.process_key_event(keyval, 0, IBus.ModifierType.RELEASE_MASK)
    pump(150)


def type_text(text):
    for ch in text:
        key(IBus.unicode_to_keyval(ch))


failures = []


def check(name, got, want):
    status = "ok  " if got == want else "FAIL"
    print(f"{status} {name}: {got!r}" + ("" if got == want else f" (want {want!r})"))
    if got != want:
        failures.append(name)


# 1. Convert and commit with Enter.
type_text("mingalarpar")
check("preedit while typing", preedit[-1] if preedit else None, "မင်္ဂလာပါ")
key(IBus.KEY_Return)
check("Enter commits", "".join(committed), "မင်္ဂလာပါ")

# 2. A comma after a word commits the word, then Burmese punctuation.
#    (A "." right after a syllable is the creaky tone mark, so it isn't tested here.)
committed.clear()
type_text("naykaunglar,")
check("word + comma", "".join(committed), "နေကောင်းလား၊")

# 3. Space moves to the next candidate (doesn't commit).
committed.clear()
type_text("sar")
key(IBus.KEY_space)
check("Space doesn't commit", "".join(committed), "")
key(IBus.KEY_Escape)
check("Esc cancels", "".join(committed), "")

# 5. The user's files (core/src/userfiles.rs): learned data is saved, a word
#    added to the word list comes first after the next focus, and a reset
#    request from the settings window is honoured.
import os  # noqa: E402

import upgrade_checks  # noqa: E402

data = upgrade_checks.DATA
check("learned data saved", os.path.exists(os.path.join(data, "user.tsv")), True)
upgrade_checks.run(check)
WORD = "ဇုပ်"  # "zoat": not the first suggestion out of the box
with open(os.path.join(data, "custom.tsv"), "w", encoding="utf-8") as f:
    f.write(WORD + "\n")
ic.focus_out()
pump(200)
ic.focus_in()
pump(500)
committed.clear()
type_text("zoat")
key(IBus.KEY_Return)
check("own word comes first", "".join(committed), WORD)
open(os.path.join(data, "reset-learning"), "w").close()
ic.focus_out()
pump(200)
ic.focus_in()
pump(500)
check("reset request picked up", os.path.exists(os.path.join(data, "reset-learning")), False)

# 4. Password fields: the engine stays out of the way (checked last: the field stays a password field).
committed.clear()
ic.set_content_type(IBus.InputPurpose.PASSWORD, 0)
pump(200)
handled = ic.process_key_event(IBus.unicode_to_keyval("m"), 0, 0)
check("password field passes keys through", handled, False)

if failures:
    sys.exit(f"{len(failures)} check(s) failed: {', '.join(failures)}")
print("all IBus checks passed")
