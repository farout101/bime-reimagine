/* C interface to the Burmify engine (ffi/src/lib.rs).
 *
 * One BurmifyEngine per process, one BurmifySession per input context.
 * Strings returned by this library are UTF-8 and must be freed with
 * burmify_string_free(). Functions never abort on internal errors; they
 * return 0 / NULL instead. */
#ifndef BURMIFY_H
#define BURMIFY_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct BurmifyEngine BurmifyEngine;
typedef struct BurmifySession BurmifySession;

enum {
    BURMIFY_KEY_CHAR = 0, /* codepoint argument is the character */
    BURMIFY_KEY_SPACE = 1,
    BURMIFY_KEY_ENTER = 2,
    BURMIFY_KEY_BACKSPACE = 3,
    BURMIFY_KEY_ESCAPE = 4,
    BURMIFY_KEY_UP = 5,
    BURMIFY_KEY_DOWN = 6,
    BURMIFY_KEY_TAB = 7,
    BURMIFY_KEY_PAGE_UP = 8,
    BURMIFY_KEY_PAGE_DOWN = 9,
    BURMIFY_KEY_TOGGLE_MODE = 10, /* lone Shift tap: Burmese <-> English */
    BURMIFY_KEY_DELETE_CANDIDATE = 11, /* Ctrl+Delete: forget the highlighted candidate (save afterwards) */
    BURMIFY_KEY_LEFT = 12,        /* while composing: edit word by word, focus previous word */
    BURMIFY_KEY_RIGHT = 13,       /* ... focus next word */
    BURMIFY_KEY_SHIFT_LEFT = 14,  /* ... focused word one input letter shorter */
    BURMIFY_KEY_SHIFT_RIGHT = 15  /* ... focused word one input letter longer */
};

/* Flags returned by burmify_session_key / burmify_session_select. */
enum {
    BURMIFY_HANDLED = 1,    /* key consumed; otherwise forward it to the app */
    BURMIFY_HAS_COMMIT = 2, /* call burmify_session_take_commit and insert the text */
    BURMIFY_COMPOSING = 4,  /* show preedit + candidates */
    BURMIFY_ENGLISH = 8     /* English (pass-through) mode is on */
};

/* Field purpose, from the OS (IBus input purpose/hints, TSF input scope). */
enum {
    BURMIFY_PURPOSE_NORMAL = 0,
    BURMIFY_PURPOSE_PRIVATE = 1,  /* convert as usual, learn nothing */
    BURMIFY_PURPOSE_PASSWORD = 2  /* every key passes through untouched */
};

/* user_data_path: the learned-data file (…/user.tsv); its folder also holds the
   user's word list (custom.tsv) and import / reset requests from the settings
   window. burmify_engine_refresh picks up changes to them: call it on focus-in. */
BurmifyEngine *burmify_engine_new(const char *user_data_path /* nullable */);
void burmify_engine_free(BurmifyEngine *engine);
int32_t burmify_engine_load_dictionary(BurmifyEngine *engine, const char *tsv_path);
bool burmify_engine_save(BurmifyEngine *engine);
bool burmify_engine_refresh(BurmifyEngine *engine);

/* Queue an import or reset in the current user's shared storage. */
bool burmify_request_import(const char *text);
bool burmify_request_reset(void);

BurmifySession *burmify_session_new(void);
void burmify_session_free(BurmifySession *session);
uint32_t burmify_session_key(BurmifyEngine *engine, BurmifySession *session, uint32_t key, uint32_t codepoint);
uint32_t burmify_session_select(BurmifyEngine *engine, BurmifySession *session, uint32_t index);
void burmify_session_reset(BurmifySession *session);
void burmify_session_set_purpose(BurmifySession *session, uint32_t purpose);
/* The app the session types into (program name), to reset context when the app changes. */
void burmify_session_set_app(BurmifySession *session, const char *app /* nullable */);

/* Settings file (NULL path: burmify_settings_path()). Returns BURMIFY_SETTINGS_* bits. */
enum {
    BURMIFY_SETTINGS_TOGGLE_SHIFT = 1, /* lone Shift tap switches Burmese/English */
    BURMIFY_SETTINGS_TOGGLE_CTRL = 2,  /* lone Ctrl tap switches Burmese/English */
    BURMIFY_SETTINGS_HORIZONTAL = 4    /* lay the candidate list out horizontally */
};
uint32_t burmify_session_apply_settings(BurmifySession *session, const char *path /* nullable */);
void burmify_session_configure(BurmifySession *session, bool space_commits, bool punctuation, bool digits);

char *burmify_session_take_commit(BurmifySession *session);
char *burmify_session_preedit(const BurmifySession *session);
char *burmify_session_raw(const BurmifySession *session);
uint32_t burmify_session_candidate_count(const BurmifySession *session);
char *burmify_session_candidate(const BurmifySession *session, uint32_t index);
uint32_t burmify_session_selected(const BurmifySession *session);
/* Word-by-word editing: focused word's range in the preedit (code points).
   Returns 0 in normal mode. */
uint32_t burmify_session_focus(const BurmifySession *session, uint32_t *start, uint32_t *end);
uint32_t burmify_session_page_size(const BurmifySession *session);

/* Default file locations (~/.local/share/burmify/user.tsv and
   ~/.config/burmify/settings.toml on Linux, %APPDATA%\Burmify\ on Windows,
   ~/Library/Application Support/Burmify/ on macOS). The first call moves an
   older version's folders (burmese-ime, BurmeseIME) there. NULL without a
   home folder. Free with burmify_string_free. */
char *burmify_user_data_path(void);
char *burmify_settings_path(void);

void burmify_string_free(char *s);

#ifdef __cplusplus
}
#endif

#endif /* BURMIFY_H */
