/* C interface to the Burmese phonetic IME engine (ffi/src/lib.rs).
 *
 * One BimeEngine per process, one BimeSession per input context.
 * Strings returned by this library are UTF-8 and must be freed with
 * bime_string_free(). Functions never abort on internal errors; they
 * return 0 / NULL instead. */
#ifndef BURMESE_IME_H
#define BURMESE_IME_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct BimeEngine BimeEngine;
typedef struct BimeSession BimeSession;

enum {
    BIME_KEY_CHAR = 0, /* codepoint argument is the character */
    BIME_KEY_SPACE = 1,
    BIME_KEY_ENTER = 2,
    BIME_KEY_BACKSPACE = 3,
    BIME_KEY_ESCAPE = 4,
    BIME_KEY_UP = 5,
    BIME_KEY_DOWN = 6,
    BIME_KEY_TAB = 7,
    BIME_KEY_PAGE_UP = 8,
    BIME_KEY_PAGE_DOWN = 9,
    BIME_KEY_TOGGLE_MODE = 10, /* lone Shift tap: Burmese <-> English */
    BIME_KEY_DELETE_CANDIDATE = 11, /* Ctrl+Delete: forget the highlighted candidate (save afterwards) */
    BIME_KEY_LEFT = 12,        /* while composing: edit word by word, focus previous word */
    BIME_KEY_RIGHT = 13,       /* ... focus next word */
    BIME_KEY_SHIFT_LEFT = 14,  /* ... focused word one input letter shorter */
    BIME_KEY_SHIFT_RIGHT = 15  /* ... focused word one input letter longer */
};

/* Flags returned by bime_session_key / bime_session_select. */
enum {
    BIME_HANDLED = 1,    /* key consumed; otherwise forward it to the app */
    BIME_HAS_COMMIT = 2, /* call bime_session_take_commit and insert the text */
    BIME_COMPOSING = 4,  /* show preedit + candidates */
    BIME_ENGLISH = 8     /* English (pass-through) mode is on */
};

/* Field purpose, from the OS (IBus input purpose/hints, TSF input scope). */
enum {
    BIME_PURPOSE_NORMAL = 0,
    BIME_PURPOSE_PRIVATE = 1,  /* convert as usual, learn nothing */
    BIME_PURPOSE_PASSWORD = 2  /* every key passes through untouched */
};

/* user_data_path: the learned-data file (…/user.tsv); its folder also holds the
   user's word list (custom.tsv) and import / reset requests from the settings
   window. bime_engine_refresh picks up changes to them: call it on focus-in. */
BimeEngine *bime_engine_new(const char *user_data_path /* nullable */);
void bime_engine_free(BimeEngine *engine);
int32_t bime_engine_load_dictionary(BimeEngine *engine, const char *tsv_path);
bool bime_engine_save(BimeEngine *engine);
bool bime_engine_refresh(BimeEngine *engine);

BimeSession *bime_session_new(void);
void bime_session_free(BimeSession *session);
uint32_t bime_session_key(BimeEngine *engine, BimeSession *session, uint32_t key, uint32_t codepoint);
uint32_t bime_session_select(BimeEngine *engine, BimeSession *session, uint32_t index);
void bime_session_reset(BimeSession *session);
void bime_session_set_purpose(BimeSession *session, uint32_t purpose);
/* The app the session types into (program name), for per-app learning. */
void bime_session_set_app(BimeSession *session, const char *app /* nullable */);

/* Settings file (NULL path: ~/.config/burmese-ime/settings.toml or
   %APPDATA%\BurmeseIME\settings.toml). Returns BIME_SETTINGS_* bits. */
enum {
    BIME_SETTINGS_TOGGLE_SHIFT = 1, /* lone Shift tap switches Burmese/English */
    BIME_SETTINGS_TOGGLE_CTRL = 2,  /* lone Ctrl tap switches Burmese/English */
    BIME_SETTINGS_HORIZONTAL = 4    /* lay the candidate list out horizontally */
};
uint32_t bime_session_apply_settings(BimeSession *session, const char *path /* nullable */);
void bime_session_configure(BimeSession *session, bool space_commits, bool punctuation, bool digits);

char *bime_session_take_commit(BimeSession *session);
char *bime_session_preedit(const BimeSession *session);
char *bime_session_raw(const BimeSession *session);
uint32_t bime_session_candidate_count(const BimeSession *session);
char *bime_session_candidate(const BimeSession *session, uint32_t index);
uint32_t bime_session_selected(const BimeSession *session);
/* Word-by-word editing: focused word's range in the preedit (code points).
   Returns 0 in normal mode. */
uint32_t bime_session_focus(const BimeSession *session, uint32_t *start, uint32_t *end);
uint32_t bime_session_page_size(const BimeSession *session);

void bime_string_free(char *s);

#ifdef __cplusplus
}
#endif

#endif /* BURMESE_IME_H */
