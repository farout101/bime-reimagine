Burmify for Windows
===================

Type Burmese the way it sounds, in Latin letters, and get Unicode Burmese:
  mingalarpar  ->  မင်္ဂလာပါ

Turn it on (once):
  Settings > Time & language > Language & region > Add a language > Burmese
  (Myanmar). Then Burmese > Language options > Keyboards > Add a keyboard >
  Burmese (Burmify).

Switch keyboards: Win + Space.

Typing:
  Space / Down / Up   move through candidates
  1-9 or Enter        commit a candidate
  Esc / Backspace     cancel / edit
  Left / Right        edit word by word (then Space / Down / 1-9 choose for
                      the focused word; Shift+Left/Right resize it)
  Ctrl+Delete         forget the highlighted candidate
  Tap Shift alone     toggle Burmese / English (key can be changed)
  . (in a word)       creaky tone (nay. -> နေ့)
  : (in a word)       high tone (kar: -> ကား)
  , and . otherwise   ၊ and ။

Settings: Start menu > "Burmify Settings" (Space key, toggle key,
Burmese digits/punctuation, candidates per page, layout, text size, colours,
learning). Changes apply from the next word you type.

Desktop apps in your Windows account share learned words in
%APPDATA%\Burmify\user.tsv. Settings are stored in
%APPDATA%\Burmify\settings.toml (versions before 0.2.0 used
%APPDATA%\BurmeseIME; it is moved there on first use). Everything stays on
your computer.

Full user guide (how to type every sound, settings, troubleshooting):
https://github.com/farout101/burmify/blob/master/docs/USER_GUIDE.md

Website: https://burmify.site
Source:  https://github.com/farout101/burmify
Thanks: the dictionary comes from myWord by Sayar Ye Kyaw Thu and the
contributors who segmented its corpus (https://github.com/ye-kyaw-thu/myWord).

License: Apache License 2.0 (see LICENSE.txt in this folder). The dictionary
data is used under the MIT License, see THIRD_PARTY_NOTICES.txt.
