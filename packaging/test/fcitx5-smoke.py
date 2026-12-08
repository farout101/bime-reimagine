#!/usr/bin/python3
"""End-to-end check of the installed Fcitx 5 add-on: talks to a running fcitx5
over its D-Bus frontend like a GTK/Qt app does (see packaging/test/smoke.sh)."""

import sys

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

bus = Gio.bus_get_sync(Gio.BusType.SESSION)
loop = GLib.MainLoop()
SERVICE = "org.fcitx.Fcitx5"


def pump(ms=200):
    GLib.timeout_add(ms, loop.quit)
    loop.run()


def call(path, iface, method, args=None, reply=None):
    return bus.call_sync(SERVICE, path, iface, method, args,
                         GLib.VariantType(reply) if reply else None, 0, 5000, None)


for _ in range(100):
    try:
        call("/controller", "org.fcitx.Fcitx.Controller1", "CurrentInputMethod", reply="(s)")
        break
    except GLib.Error:
        pump(100)

path, _ = call("/org/freedesktop/portal/inputmethod", "org.fcitx.Fcitx.InputMethod1",
               "CreateInputContext", GLib.Variant("(a(ss))", ([("program", "burmify-smoke")],)),
               reply="(oay)").unpack()
IC = "org.fcitx.Fcitx.InputContext1"
committed, preedit = [], []


def on_signal(_conn, _sender, _path, _iface, name, params):
    if name == "CommitString":
        committed.append(params.unpack()[0])
    elif name == "UpdateFormattedPreedit":
        preedit.append("".join(t for t, _ in params.unpack()[0]))


bus.signal_subscribe(SERVICE, IC, None, path, None, Gio.DBusSignalFlags.NONE, on_signal)
PREEDIT, FORMATTED_PREEDIT, PASSWORD = 1 << 1, 1 << 4, 1 << 3
call(path, IC, "SetCapability", GLib.Variant("(t)", (PREEDIT | FORMATTED_PREEDIT,)))
call(path, IC, "FocusIn")
call("/controller", "org.fcitx.Fcitx.Controller1", "SetCurrentIM", GLib.Variant("(s)", ("burmese-phonetic",)))
pump(500)
im = call("/controller", "org.fcitx.Fcitx.Controller1", "CurrentInputMethod", reply="(s)").unpack()[0]
assert im == "burmese-phonetic", f"current input method: {im!r}"

KEYSYMS = {" ": 0x20, ",": 0x2C, "\n": 0xFF0D, "\x1b": 0xFF1B}


def key(sym):
    handled = call(path, IC, "ProcessKeyEvent", GLib.Variant("(uuubu)", (sym, 0, 0, False, 0)),
                   reply="(b)").unpack()[0]
    call(path, IC, "ProcessKeyEvent", GLib.Variant("(uuubu)", (sym, 0, 0, True, 0)), reply="(b)")
    pump(60)
    return handled


def type_text(text):
    for ch in text:
        key(KEYSYMS.get(ch, ord(ch)))


failures = []


def check(name, got, want):
    ok = got == want
    print(("ok   " if ok else "FAIL ") + f"{name}: {got!r}" + ("" if ok else f" (want {want!r})"))
    if not ok:
        failures.append(name)


type_text("mingalarpar")
check("preedit while typing", preedit[-1] if preedit else None, "မင်္ဂလာပါ")
type_text("\n")
check("Enter commits", "".join(committed), "မင်္ဂလာပါ")
committed.clear()
type_text("naykaunglar,")
check("word + comma", "".join(committed), "နေကောင်းလား၊")
committed.clear()
type_text("sar ")
check("Space doesn't commit", "".join(committed), "")
type_text("\x1b")
check("Esc cancels", "".join(committed), "")
# 5. The user's files (core/src/userfiles.rs): learned data is saved, a word
#    added to the word list comes first after the next focus, and a reset
#    request from the settings window is honoured.
import os  # noqa: E402

data = os.path.join(os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share"), "burmese-ime")
check("learned data saved", os.path.exists(os.path.join(data, "user.tsv")), True)
WORD = "ဇုပ်"  # "zoat": not the first suggestion out of the box
with open(os.path.join(data, "custom.tsv"), "w", encoding="utf-8") as f:
    f.write(WORD + "\n")
call(path, IC, "FocusOut")
pump(200)
call(path, IC, "FocusIn")
pump(500)
committed.clear()
type_text("zoat")
type_text("\n")
check("own word comes first", "".join(committed), WORD)
open(os.path.join(data, "reset-learning"), "w").close()
call(path, IC, "FocusOut")
pump(200)
call(path, IC, "FocusIn")
pump(500)
check("reset request picked up", os.path.exists(os.path.join(data, "reset-learning")), False)

call(path, IC, "SetCapability", GLib.Variant("(t)", (PREEDIT | FORMATTED_PREEDIT | PASSWORD,)))
pump(100)
check("password field passes keys through", key(ord("m")), False)

if failures:
    sys.exit(f"{len(failures)} check(s) failed: {', '.join(failures)}")
print("all Fcitx 5 checks passed")
