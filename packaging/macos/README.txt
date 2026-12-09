Burmify for macOS
=================

This development ZIP supports Apple silicon and Intel on macOS 11 and later.
The CI build is ad-hoc signed and has no Apple notarization ticket. If macOS
blocks a downloaded build, build it locally from the published source.

Manual per-user installation
----------------------------

Use either this manual installation or the system-wide .pkg installer.
If you switch methods, remove the old app copy first and log out.

1. Extract the ZIP. In Finder choose Go > Go to Folder and enter ~/Library.
2. Create an Input Methods folder if needed and copy Burmify.app there
   (~/Library/Input Methods). If an older "Burmese Phonetic IME.app" is in
   that folder or in /Library/Input Methods, remove it first.
3. Log out and back in. Under System Settings > Keyboard > Text Input > Edit,
   add Burmese (Burmify). Select it from the input menu.
   On older macOS versions, use System Preferences > Keyboard > Input Sources.
4. In TextEdit, type mingalarpar, use Space to browse candidates, and press
   Enter to commit. Tap Shift on its own to switch Burmese / English.

Before replacing or removing the app, switch to another input source and log
out after the change. To uninstall, also remove it from your input sources.

Desktop apps in your macOS account share learned words in
~/Library/Application Support/Burmify/user.tsv. The same folder holds settings.
Burmify moves data from ~/Library/Application Support/BurmeseIME/ on first use
if you had a version earlier than 0.2.0.
Website: https://burmify.site
See the repository's packaging guide for building from source:
https://github.com/farout101/burmify
