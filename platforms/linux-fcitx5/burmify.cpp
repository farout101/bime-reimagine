// Fcitx 5 adapter for Burmify (KDE Plasma and other desktops
// that use Fcitx 5). Mirrors platforms/linux-ibus/ibus-engine-burmify: it only
// translates keys and draws; all input behaviour lives in the Rust core
// (linked statically, see CMakeLists.txt). Shares learned words and settings
// with the IBus version (~/.local/share/burmify, ~/.config/burmify).

#include <burmify.h>

#include <fcitx-utils/capabilityflags.h>
#include <fcitx-utils/key.h>
#include <fcitx-utils/keysym.h>
#include <fcitx-utils/utf8.h>
#include <fcitx/addonfactory.h>
#include <fcitx/addoninstance.h>
#include <fcitx/addonmanager.h>
#include <fcitx/candidatelist.h>
#include <fcitx/event.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputcontextmanager.h>
#include <fcitx/inputcontextproperty.h>
#include <fcitx/inputmethodengine.h>
#include <fcitx/inputpanel.h>
#include <fcitx/instance.h>
#include <fcitx/userinterface.h>

#include <cstdlib>
#include <memory>
#include <string>
#include <sys/stat.h>

namespace {

std::string takeString(char *s) {
    if (!s) {
        return {};
    }
    std::string out(s);
    burmify_string_free(s);
    return out;
}

/// ~/.local/share/burmify/user.tsv; the engine library moves an older
/// version's ~/.local/share/burmese-ime there first.
std::string userDataPath() { return takeString(burmify_user_data_path()); }

/// ~/.config/burmify/settings.toml (moved there from ~/.config/burmese-ime).
std::string settingsPath() { return takeString(burmify_settings_path()); }

long long mtimeOf(const std::string &path) {
    struct stat st {};
    if (stat(path.c_str(), &st) != 0) {
        return 0;
    }
    return static_cast<long long>(st.st_mtim.tv_sec) * 1000000000LL + st.st_mtim.tv_nsec;
}

const char *nullOrPath(const std::string &path) { return path.empty() ? nullptr : path.c_str(); }

/// Byte offset of code point `n` in UTF-8 `s`.
size_t byteOffset(const std::string &s, size_t n) {
    auto it = s.begin();
    for (size_t i = 0; i < n && it != s.end(); i++) {
        it = fcitx::utf8::nextChar(it);
    }
    return static_cast<size_t>(it - s.begin());
}

/// Per input context: one engine session plus key-tap tracking.
class State : public fcitx::InputContextProperty {
public:
    State() : session(burmify_session_new()) {}
    ~State() override { burmify_session_free(session); }
    BurmifySession *session;
    bool tapAlone = false;
    bool english = false;
    long long settingsStamp = -1;
    uint32_t settingsBits = BURMIFY_SETTINGS_TOGGLE_SHIFT;
};

class BurmifyEngineAddon;

class Candidate : public fcitx::CandidateWord {
public:
    Candidate(BurmifyEngineAddon *engine, uint32_t index, std::string text)
        : fcitx::CandidateWord(fcitx::Text(std::move(text))), engine_(engine), index_(index) {}
    void select(fcitx::InputContext *ic) const override;

private:
    BurmifyEngineAddon *engine_;
    uint32_t index_;
};

class BurmifyEngineAddon : public fcitx::InputMethodEngineV2 {
public:
    explicit BurmifyEngineAddon(fcitx::Instance *instance)
        : instance_(instance), engine_(burmify_engine_new(nullOrPath(userDataPath()))),
          factory_([](fcitx::InputContext &) { return new State; }) {
        instance_->inputContextManager().registerProperty("burmifyState", &factory_);
    }
    ~BurmifyEngineAddon() override {
        burmify_engine_save(engine_);
        burmify_engine_free(engine_);
    }

    // Fcitx activates the engine whenever a text field using it gets focus.
    void activate(const fcitx::InputMethodEntry &, fcitx::InputContextEvent &event) override {
        auto *ic = event.inputContext();
        State *st = state(ic);
        loadSettings(st);
        // The user's word list, imports / resets from the settings window.
        burmify_engine_refresh(engine_);
        const std::string app = ic->program();
        burmify_session_set_app(st->session, app.empty() ? nullptr : app.c_str());
    }

    void deactivate(const fcitx::InputMethodEntry &entry, fcitx::InputContextEvent &event) override {
        reset(entry, event);
    }

    void reset(const fcitx::InputMethodEntry &, fcitx::InputContextEvent &event) override {
        auto *ic = event.inputContext();
        burmify_session_reset(state(ic)->session);
        updateUI(ic);
    }

    std::string subModeLabelImpl(const fcitx::InputMethodEntry &, fcitx::InputContext &ic) override {
        return state(&ic)->english ? "A" : "မ";
    }

    void keyEvent(const fcitx::InputMethodEntry &, fcitx::KeyEvent &event) override {
        auto *ic = event.inputContext();
        State *st = state(ic);
        setPurpose(ic, st);
        const auto caps = ic->capabilityFlags();
        if (caps.test(fcitx::CapabilityFlag::Password)) {
            st->tapAlone = false;
            return; // password / PIN field: every key goes to the app untouched
        }
        const fcitx::Key key = event.key();
        const fcitx::KeySym sym = key.sym();

        // A lone tap of the toggle key (press + release, nothing between)
        // switches Burmese/English. Other modifiers alone never touch the word.
        if (key.isModifier()) {
            if (isToggleKey(st, sym)) {
                if (!event.isRelease()) {
                    st->tapAlone = true;
                } else if (st->tapAlone) {
                    st->tapAlone = false;
                    feed(ic, st, BURMIFY_KEY_TOGGLE_MODE, 0);
                }
            }
            return;
        }
        st->tapAlone = false;
        if (event.isRelease()) {
            return;
        }

        const bool composing = isComposing(st);
        const auto states = key.states();
        const bool ctrl = states.test(fcitx::KeyState::Ctrl);
        const bool shift = states.test(fcitx::KeyState::Shift);
        const bool passMods = ctrl || states.test(fcitx::KeyState::Alt) ||
                              states.test(fcitx::KeyState::Super) || states.test(fcitx::KeyState::Super2);

        if (composing && ctrl && (sym == FcitxKey_Delete || sym == FcitxKey_KP_Delete)) {
            feed(ic, st, BURMIFY_KEY_DELETE_CANDIDATE, 0);
            burmify_engine_save(engine_);
            event.filterAndAccept();
            return;
        }
        if (composing && !passMods) {
            if (sym == FcitxKey_Left || sym == FcitxKey_KP_Left) {
                feed(ic, st, shift ? BURMIFY_KEY_SHIFT_LEFT : BURMIFY_KEY_LEFT, 0);
                event.filterAndAccept();
                return;
            }
            if (sym == FcitxKey_Right || sym == FcitxKey_KP_Right) {
                feed(ic, st, shift ? BURMIFY_KEY_SHIFT_RIGHT : BURMIFY_KEY_RIGHT, 0);
                event.filterAndAccept();
                return;
            }
        }
        if (passMods) {
            if (composing) { // e.g. Ctrl+S mid-word: keep the word, then let the shortcut through
                feed(ic, st, BURMIFY_KEY_ENTER, 0);
            }
            return;
        }

        uint32_t code = special(sym);
        uint32_t cp = 0;
        if (code == UINT32_MAX) {
            cp = fcitx::Key::keySymToUnicode(sym);
            if (cp < 0x20 || cp == 0x7f) {
                if (composing) { // Home, End, …: commit, then let the key move the cursor
                    feed(ic, st, BURMIFY_KEY_ENTER, 0);
                }
                return;
            }
            code = BURMIFY_KEY_CHAR;
        }
        const uint32_t flags = burmify_session_key(engine_, st->session, code, cp);
        std::string commit = (flags & BURMIFY_HAS_COMMIT) ? takeString(burmify_session_take_commit(st->session)) : "";
        if (!commit.empty() && !(flags & BURMIFY_HANDLED) && code == BURMIFY_KEY_CHAR) {
            // The engine ended the word on this character: insert both, in order.
            commit += fcitx::utf8::UCS4ToUTF8(cp);
            commitText(ic, commit);
            st->english = flags & BURMIFY_ENGLISH;
            updateUI(ic);
            event.filterAndAccept();
            return;
        }
        commitText(ic, commit);
        st->english = flags & BURMIFY_ENGLISH;
        updateUI(ic);
        if (flags & BURMIFY_HANDLED) {
            event.filterAndAccept();
        }
    }

    void selectCandidate(fcitx::InputContext *ic, uint32_t index) {
        State *st = state(ic);
        const uint32_t flags = burmify_session_select(engine_, st->session, index);
        if (flags & BURMIFY_HAS_COMMIT) {
            commitText(ic, takeString(burmify_session_take_commit(st->session)));
        }
        updateUI(ic);
    }

private:
    State *state(fcitx::InputContext *ic) { return ic->propertyFor(&factory_); }

    static uint32_t special(fcitx::KeySym sym) {
        switch (sym) {
        case FcitxKey_space: return BURMIFY_KEY_SPACE;
        case FcitxKey_Return:
        case FcitxKey_KP_Enter: return BURMIFY_KEY_ENTER;
        case FcitxKey_BackSpace: return BURMIFY_KEY_BACKSPACE;
        case FcitxKey_Escape: return BURMIFY_KEY_ESCAPE;
        case FcitxKey_Up:
        case FcitxKey_KP_Up: return BURMIFY_KEY_UP;
        case FcitxKey_Down:
        case FcitxKey_KP_Down: return BURMIFY_KEY_DOWN;
        case FcitxKey_Tab: return BURMIFY_KEY_TAB;
        case FcitxKey_Page_Up:
        case FcitxKey_KP_Page_Up: return BURMIFY_KEY_PAGE_UP;
        case FcitxKey_Page_Down:
        case FcitxKey_KP_Page_Down: return BURMIFY_KEY_PAGE_DOWN;
        default: return UINT32_MAX;
        }
    }

    static bool isToggleKey(const State *st, fcitx::KeySym sym) {
        if (st->settingsBits & BURMIFY_SETTINGS_TOGGLE_SHIFT) {
            return sym == FcitxKey_Shift_L || sym == FcitxKey_Shift_R;
        }
        if (st->settingsBits & BURMIFY_SETTINGS_TOGGLE_CTRL) {
            return sym == FcitxKey_Control_L || sym == FcitxKey_Control_R;
        }
        return false;
    }

    /// Password fields get no input method; sensitive (private/incognito)
    /// fields convert but never learn. Only changes between words.
    void setPurpose(fcitx::InputContext *ic, State *st) {
        if (isComposing(st)) {
            return;
        }
        const auto caps = ic->capabilityFlags();
        uint32_t purpose = BURMIFY_PURPOSE_NORMAL;
        if (caps.test(fcitx::CapabilityFlag::Password)) {
            purpose = BURMIFY_PURPOSE_PASSWORD;
        } else if (caps.test(fcitx::CapabilityFlag::Sensitive)) {
            purpose = BURMIFY_PURPOSE_PRIVATE;
        }
        burmify_session_set_purpose(st->session, purpose);
    }

    void loadSettings(State *st) {
        const std::string path = settingsPath();
        const long long stamp = mtimeOf(path);
        if (stamp == st->settingsStamp) {
            return;
        }
        st->settingsStamp = stamp;
        st->settingsBits = burmify_session_apply_settings(st->session, path.c_str());
    }

    bool isComposing(State *st) {
        return burmify_session_candidate_count(st->session) > 0 ||
               !takeString(burmify_session_raw(st->session)).empty();
    }

    void feed(fcitx::InputContext *ic, State *st, uint32_t key, uint32_t cp) {
        const uint32_t flags = burmify_session_key(engine_, st->session, key, cp);
        if (flags & BURMIFY_HAS_COMMIT) {
            commitText(ic, takeString(burmify_session_take_commit(st->session)));
        }
        st->english = flags & BURMIFY_ENGLISH;
        updateUI(ic);
    }

    void commitText(fcitx::InputContext *ic, const std::string &text) {
        if (text.empty()) {
            return;
        }
        ic->commitString(text);
        burmify_engine_save(engine_);
    }

    void updateUI(fcitx::InputContext *ic) {
        State *st = state(ic);
        auto &panel = ic->inputPanel();
        panel.reset();
        const std::string raw = takeString(burmify_session_raw(st->session));
        if (!raw.empty()) {
            std::string preedit = takeString(burmify_session_preedit(st->session));
            if (preedit.empty()) {
                preedit = raw;
            }
            fcitx::Text text;
            uint32_t a = 0, b = 0;
            const fcitx::TextFormatFlags plain = fcitx::TextFormatFlag::Underline;
            if (burmify_session_focus(st->session, &a, &b)) {
                // Word-by-word editing: the focused word stands out.
                const size_t ba = byteOffset(preedit, a), bb = byteOffset(preedit, b);
                text.append(preedit.substr(0, ba), plain);
                text.append(preedit.substr(ba, bb - ba),
                            fcitx::TextFormatFlags{fcitx::TextFormatFlag::Underline, fcitx::TextFormatFlag::HighLight});
                text.append(preedit.substr(bb), plain);
                text.setCursor(static_cast<int>(bb));
            } else {
                text.append(preedit, plain);
                text.setCursor(static_cast<int>(preedit.size()));
            }
            if (ic->capabilityFlags().test(fcitx::CapabilityFlag::Preedit)) {
                panel.setClientPreedit(text);
            } else {
                panel.setPreedit(text);
            }
            panel.setAuxUp(fcitx::Text(raw));

            const uint32_t count = burmify_session_candidate_count(st->session);
            if (count > 0) {
                auto list = std::make_unique<fcitx::CommonCandidateList>();
                const uint32_t pageSize = std::max<uint32_t>(1, burmify_session_page_size(st->session));
                list->setPageSize(static_cast<int>(pageSize));
                list->setLayoutHint((st->settingsBits & BURMIFY_SETTINGS_HORIZONTAL) ? fcitx::CandidateLayoutHint::Horizontal
                                                                                  : fcitx::CandidateLayoutHint::Vertical);
                list->setLabels();
                for (uint32_t i = 0; i < count; i++) {
                    list->append<Candidate>(this, i, takeString(burmify_session_candidate(st->session, i)));
                }
                const uint32_t selected = burmify_session_selected(st->session);
                list->setPage(static_cast<int>(selected / pageSize));
                list->setGlobalCursorIndex(static_cast<int>(selected));
                panel.setCandidateList(std::move(list));
            }
        }
        ic->updatePreedit();
        ic->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
        ic->updateUserInterface(fcitx::UserInterfaceComponent::StatusArea);
    }

    fcitx::Instance *instance_;
    BurmifyEngine *engine_;
    fcitx::FactoryFor<State> factory_;
};

void Candidate::select(fcitx::InputContext *ic) const { engine_->selectCandidate(ic, index_); }

class BurmifyEngineAddonFactory : public fcitx::AddonFactory {
    fcitx::AddonInstance *create(fcitx::AddonManager *manager) override {
        return new BurmifyEngineAddon(manager->instance());
    }
};

} // namespace

FCITX_ADDON_FACTORY(BurmifyEngineAddonFactory);
