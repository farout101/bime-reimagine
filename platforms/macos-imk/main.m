#import <Cocoa/Cocoa.h>
#import <Carbon/Carbon.h>
#import <InputMethodKit/InputMethodKit.h>

#include "burmese_ime.h"

static BimeEngine *engine;
static NSString *settingsPath;
static const NSRange ClientReplacement = {NSNotFound, 0};

static NSString *takeString(char *utf8) {
    if (!utf8) {
        return nil;
    }
    NSString *text = [NSString stringWithUTF8String:utf8];
    bime_string_free(utf8);
    return text;
}

@interface BurmeseInputController : IMKInputController
@end

@implementation BurmeseInputController {
    BimeSession *_session;
    IMKCandidates *_panel;
    NSArray<NSString *> *_visibleCandidates;
    uint32_t _pageStart;
    NSEventModifierFlags _toggleModifier;
    BOOL _togglePressedAlone;
    BOOL _composing;
}

- (instancetype)initWithServer:(IMKServer *)server delegate:(id)delegate client:(id)client {
    self = [super initWithServer:server delegate:delegate client:client];
    if (self) {
        _session = bime_session_new();
        _panel = [[IMKCandidates alloc] initWithServer:server panelType:kIMKSingleColumnScrollingCandidatePanel];
        [_panel setDismissesAutomatically:NO];
        [self loadSettings];
    }
    return self;
}

- (void)dealloc {
    bime_session_free(_session);
}

- (void)loadSettings {
    uint32_t settings = bime_session_apply_settings(_session, settingsPath.fileSystemRepresentation);
    _toggleModifier = 0;
    if (settings & BIME_SETTINGS_TOGGLE_SHIFT) {
        _toggleModifier = NSEventModifierFlagShift;
    } else if (settings & BIME_SETTINGS_TOGGLE_CTRL) {
        _toggleModifier = NSEventModifierFlagControl;
    }
    [_panel setPanelType:(settings & BIME_SETTINGS_HORIZONTAL)
        ? kIMKSingleRowSteppingCandidatePanel : kIMKSingleColumnScrollingCandidatePanel];
}

- (void)activateServer:(id)sender {
    [super activateServer:sender];
    _togglePressedAlone = NO;
    [self loadSettings];
    // The user's word list, imports / resets from settings, per-app learning.
    bime_engine_refresh(engine);
    NSString *app = [sender respondsToSelector:@selector(bundleIdentifier)] ? [sender bundleIdentifier] : nil;
    bime_session_set_app(_session, app.length ? app.UTF8String : NULL);
}

- (NSUInteger)recognizedEvents:(id)sender {
    return NSEventMaskKeyDown | NSEventMaskFlagsChanged;
}

- (NSArray *)candidates:(id)sender {
    return _visibleCandidates ?: @[];
}

- (void)updatePreedit:(id<IMKTextInput>)client {
    NSString *text = takeString(bime_session_preedit(_session)) ?: @"";
    NSMutableAttributedString *marked = [[NSMutableAttributedString alloc] initWithString:text];
    NSRange caret = NSMakeRange(text.length, 0);
    [marked addAttribute:NSUnderlineStyleAttributeName value:@(NSUnderlineStyleSingle)
                   range:NSMakeRange(0, text.length)];
    uint32_t start, end;
    // The core produces only ASCII and Burmese (both in the BMP) in live preedit.
    if (bime_session_focus(_session, &start, &end) && start <= end && end <= text.length) {
        NSRange focus = NSMakeRange(start, end - start);
        [marked addAttribute:NSUnderlineStyleAttributeName value:@(NSUnderlineStyleDouble) range:focus];
        caret.location = end;
    }
    [client setMarkedText:marked selectionRange:caret replacementRange:ClientReplacement];
}

- (void)updateCandidates {
    uint32_t pageSize = bime_session_page_size(_session);
    uint32_t selected = bime_session_selected(_session);
    uint32_t count = bime_session_candidate_count(_session);
    _pageStart = pageSize ? selected / pageSize * pageSize : 0;
    NSMutableArray<NSString *> *page = [NSMutableArray array];
    for (uint32_t i = _pageStart; i < count && i - _pageStart < pageSize; i++) {
        NSString *candidate = takeString(bime_session_candidate(_session, i));
        [page addObject:candidate ?: @""];
    }
    if (![_visibleCandidates isEqualToArray:page]) {
        _visibleCandidates = [page copy];
        [_panel updateCandidates];
    }
    if (page.count == 0) {
        [_panel hide];
        return;
    }
    if (![_panel isVisible]) {
        [_panel show:kIMKLocateCandidatesBelowHint];
    }
    NSUInteger row = selected - _pageStart;
    if (row < page.count) {
        [_panel selectCandidateWithIdentifier:[_panel candidateStringIdentifier:page[row]]];
    }
}

- (void)applyResult:(uint32_t)flags client:(id<IMKTextInput>)client {
    BOOL wasComposing = _composing;
    _composing = (flags & BIME_COMPOSING) != 0;
    if (flags & BIME_HAS_COMMIT) {
        NSString *commit = takeString(bime_session_take_commit(_session));
        if (commit) {
            [client insertText:commit replacementRange:ClientReplacement];
            bime_engine_save(engine);
        }
    } else if (wasComposing && !_composing) {
        [client setMarkedText:@"" selectionRange:NSMakeRange(0, 0) replacementRange:ClientReplacement];
    }
    if (_composing) {
        [self updatePreedit:client];
        [self updateCandidates];
    } else if (wasComposing) {
        [_panel hide];
        _visibleCandidates = nil;
    }
}

- (void)discardComposition:(id<IMKTextInput>)client {
    bime_session_reset(_session);
    [self applyResult:0 client:client];
}

- (void)commitComposition:(id)sender {
    if (IsSecureEventInputEnabled()) {
        [self discardComposition:sender];
    } else if (_composing) {
        [self applyResult:bime_session_key(engine, _session, BIME_KEY_ENTER, 0) client:sender];
    }
}

- (void)deactivateServer:(id)sender {
    [self commitComposition:sender];
    bime_session_reset(_session);
    _togglePressedAlone = NO;
    [_panel hide];
    [super deactivateServer:sender];
}

- (void)candidateSelected:(NSAttributedString *)candidate {
    id<IMKTextInput> client = self.client;
    if (!_composing || !client) {
        return;
    }
    if (IsSecureEventInputEnabled()) {
        [self discardComposition:client];
        return;
    }
    NSUInteger row = [_visibleCandidates indexOfObject:candidate.string];
    if (_visibleCandidates && row != NSNotFound) {
        uint32_t flags = bime_session_select(engine, _session, _pageStart + (uint32_t)row);
        [self applyResult:flags client:client];
    }
}

- (BOOL)handleEvent:(NSEvent *)event client:(id)sender {
    if (!_session || !engine) {
        return NO;
    }
    if (IsSecureEventInputEnabled()) {
        _togglePressedAlone = NO;
        [self discardComposition:sender];
        return NO;
    }

    NSEventModifierFlags modifiers = event.modifierFlags &
        (NSEventModifierFlagShift | NSEventModifierFlagControl |
         NSEventModifierFlagOption | NSEventModifierFlagCommand);
    if (event.type == NSEventTypeFlagsChanged) {
        BOOL toggleKey = (_toggleModifier == NSEventModifierFlagShift &&
                          (event.keyCode == kVK_Shift || event.keyCode == kVK_RightShift)) ||
                         (_toggleModifier == NSEventModifierFlagControl &&
                          (event.keyCode == kVK_Control || event.keyCode == kVK_RightControl));
        BOOL toggle = toggleKey && _togglePressedAlone && modifiers == 0;
        _togglePressedAlone = toggleKey && modifiers == _toggleModifier && !_togglePressedAlone;
        if (toggle) {
            [self applyResult:bime_session_key(engine, _session, BIME_KEY_TOGGLE_MODE, 0) client:sender];
        }
        return NO;
    }
    _togglePressedAlone = NO;

    uint32_t key = BIME_KEY_CHAR;
    uint32_t codepoint = 0;
    if (modifiers == NSEventModifierFlagControl &&
        (event.keyCode == kVK_Delete || event.keyCode == kVK_ForwardDelete) && _composing) {
        key = BIME_KEY_DELETE_CANDIDATE;
    } else if (modifiers & (NSEventModifierFlagControl | NSEventModifierFlagCommand | NSEventModifierFlagOption)) {
        [self commitComposition:sender];
        bime_session_reset(_session);
        return NO;
    } else {
        NSString *characters = event.characters;
        if (characters.length != 1) {
            [self commitComposition:sender];
            bime_session_reset(_session);
            return NO;
        }
        unichar c = [characters characterAtIndex:0];
        BOOL shifted = (modifiers & NSEventModifierFlagShift) != 0;
        switch (c) {
            case ' ': key = BIME_KEY_SPACE; break;
            case '\r': case '\n': case NSEnterCharacter: key = BIME_KEY_ENTER; break;
            case '\t': key = BIME_KEY_TAB; break;
            case 0x1b: key = BIME_KEY_ESCAPE; break;
            case NSBackspaceCharacter: case NSDeleteCharacter: key = BIME_KEY_BACKSPACE; break;
            case NSUpArrowFunctionKey: key = BIME_KEY_UP; break;
            case NSDownArrowFunctionKey: key = BIME_KEY_DOWN; break;
            case NSLeftArrowFunctionKey: key = shifted ? BIME_KEY_SHIFT_LEFT : BIME_KEY_LEFT; break;
            case NSRightArrowFunctionKey: key = shifted ? BIME_KEY_SHIFT_RIGHT : BIME_KEY_RIGHT; break;
            case NSPageUpFunctionKey: key = BIME_KEY_PAGE_UP; break;
            case NSPageDownFunctionKey: key = BIME_KEY_PAGE_DOWN; break;
            default:
                if ([[NSCharacterSet controlCharacterSet] characterIsMember:c] ||
                    (c >= NSF1FunctionKey && c <= NSModeSwitchFunctionKey)) {
                    [self commitComposition:sender];
                    bime_session_reset(_session);
                    return NO;
                }
                codepoint = c;
                break;
        }
    }
    uint32_t flags = bime_session_key(engine, _session, key, codepoint);
    [self applyResult:flags client:sender];
    if (key == BIME_KEY_DELETE_CANDIDATE) {
        bime_engine_save(engine);
    }
    return (flags & BIME_HANDLED) != 0;
}

@end

int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        NSBundle *bundle = NSBundle.mainBundle;
        NSString *connection = [bundle objectForInfoDictionaryKey:@"InputMethodConnectionName"];
        __attribute__((objc_precise_lifetime)) IMKServer *server =
            [[IMKServer alloc] initWithName:connection bundleIdentifier:bundle.bundleIdentifier];
        if (!server) {
            return 1;
        }
        NSString *dataDir = [NSHomeDirectory() stringByAppendingPathComponent:@"Library/Application Support/BurmeseIME"];
        settingsPath = [dataDir stringByAppendingPathComponent:@"settings.toml"];
        NSString *userPath = [dataDir stringByAppendingPathComponent:@"user.tsv"];
        engine = bime_engine_new(userPath.fileSystemRepresentation);
        if (!engine) {
            return 1;
        }
        [NSApp run];
        bime_engine_free(engine);
    }
    return 0;
}
