//! The TSF text service. One instance per UI thread that has text input.

use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::rc::Rc;

use burmese_ime_core::{Key, Purpose, Session, ToggleKey};
use windows::core::GUID;
use windows::core::{implement, Interface, Ref, Result, BOOL};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::TextServices::{
    IEnumTfDisplayAttributeInfo, ITfComposition, ITfCompositionSink, ITfCompositionSink_Impl,
    ITfContext, ITfContextComposition, ITfDisplayAttributeInfo, ITfDisplayAttributeProvider,
    ITfDisplayAttributeProvider_Impl, ITfEditSession, ITfEditSession_Impl, ITfFnConfigure,
    ITfFnConfigure_Impl, ITfFunction_Impl, ITfInsertAtSelection, ITfKeyEventSink,
    ITfKeyEventSink_Impl, ITfKeystrokeMgr, ITfRange, ITfTextInputProcessorEx,
    ITfTextInputProcessorEx_Impl, ITfTextInputProcessor_Impl, ITfThreadMgr, TF_AE_NONE,
    TF_ANCHOR_END, TF_ES_READWRITE, TF_ES_SYNC, TF_IAS_QUERYONLY, TF_SELECTION, TF_SELECTIONSTYLE,
};
use windows_core::IUnknownImpl;

use crate::candidates::{CandidateWindow, Style, View};
use crate::display::{self, Atoms};
use crate::keys::{translate, Translated};
use crate::Sta;

#[derive(Default)]
struct State {
    thread_mgr: Option<ITfThreadMgr>,
    client_id: u32,
    composition: Option<ITfComposition>,
    session: Session,
    tap_alone: bool,
    /// The key whose lone tap switches Burmese/English (from settings).
    toggle: Option<ToggleKey>,
    style: Style,
    window: Option<CandidateWindow>,
    /// Display attributes (underlines) registered with TSF; `None` if that failed.
    atoms: Option<Atoms>,
}

#[implement(
    ITfTextInputProcessorEx,
    ITfKeyEventSink,
    ITfCompositionSink,
    ITfFnConfigure,
    ITfDisplayAttributeProvider
)]
pub struct TextService {
    state: Sta<Rc<RefCell<State>>>,
}

impl TextService {
    pub fn new() -> Self {
        TextService {
            state: Sta(Rc::new(RefCell::new(State::default()))),
        }
    }
}

/// What the document should look like after a key.
struct Output {
    commit: Option<String>,
    /// `Some` while composing: the inline preedit.
    preedit: Option<String>,
    /// While editing word by word: the focused word in `preedit`, in UTF-16 units.
    focus: Option<(usize, usize)>,
    view: Option<View>,
}

impl TextService_Impl {
    fn activate(&self, tm: &ITfThreadMgr, tid: u32) -> Result<()> {
        {
            let mut st = self.state.0.borrow_mut();
            st.thread_mgr = Some(tm.clone());
            st.client_id = tid;
            st.window = CandidateWindow::new(crate::dll::hinstance());
            st.atoms = Atoms::register();
        }
        let km: ITfKeystrokeMgr = tm.cast()?;
        let sink: ITfKeyEventSink = self.to_interface();
        unsafe { km.AdviseKeyEventSink(tid, &sink, true) }
    }

    fn deactivate(&self) -> Result<()> {
        let (tm, tid) = {
            let mut st = self.state.0.borrow_mut();
            st.session.reset();
            st.composition = None;
            st.window = None;
            (st.thread_mgr.take(), st.client_id)
        };
        if let Some(tm) = tm {
            if let Ok(km) = tm.cast::<ITfKeystrokeMgr>() {
                unsafe {
                    let _ = km.UnadviseKeyEventSink(tid);
                }
            }
        }
        Ok(())
    }

    /// Before a new word starts, re-check what kind of field has focus
    /// (password, private, normal) and pick up changed settings. Mid-word
    /// neither can change.
    fn refresh(&self, ctx: &ITfContext) {
        let (composing, client_id) = {
            let st = self.state.0.borrow();
            (st.session.is_composing(), st.client_id)
        };
        if composing {
            return;
        }
        let purpose = crate::purpose::detect(ctx, client_id);
        let settings = crate::settings();
        crate::refresh_engine();
        let mut st = self.state.0.borrow_mut();
        st.session.set_purpose(purpose);
        st.session.config = settings.config();
        if st.session.config.app_learning {
            st.session.set_app(crate::app_name().as_deref());
        }
        st.toggle = Some(settings.toggle_key);
        st.style = Style::from_settings(&settings);
    }

    fn is_toggle(&self, key: ToggleKey) -> bool {
        self.state.0.borrow().toggle.unwrap_or(ToggleKey::Shift) == key
    }

    /// Decide whether a key-down is ours. Must not change the document.
    fn test_key(&self, ctx: &ITfContext, wparam: WPARAM, lparam: LPARAM) -> bool {
        self.refresh(ctx);
        let mut st = self.state.0.borrow_mut();
        if st.session.purpose() == Purpose::Password {
            st.tap_alone = false;
            return false;
        }
        match translate(wparam.0 as u32, lparam.0) {
            Translated::Modifier(m) => {
                st.tap_alone = st.toggle.unwrap_or(ToggleKey::Shift) == m;
                false
            }
            Translated::Pass => {
                st.tap_alone = false;
                false
            }
            Translated::Key(key) => {
                st.tap_alone = false;
                st.session.would_handle(key)
            }
        }
    }

    fn key_down(&self, ctx: &ITfContext, wparam: WPARAM, lparam: LPARAM) -> Result<bool> {
        let Translated::Key(key) = translate(wparam.0 as u32, lparam.0) else {
            return Ok(false);
        };
        self.refresh(ctx);
        if !self.state.0.borrow().session.would_handle(key) {
            return Ok(false);
        }
        let out = self.run_key(key);
        self.apply(ctx, out)?;
        Ok(true)
    }

    /// Lone tap of the toggle key: switch Burmese/English, committing any
    /// word in progress.
    fn toggle_up(&self, ctx: &ITfContext) -> Result<()> {
        let out = self.run_key(Key::ToggleMode);
        self.apply(ctx, out)
    }

    fn run_key(&self, key: Key) -> Output {
        let mut st = self.state.0.borrow_mut();
        let result = crate::with_engine(|engine| st.session.process_key(engine, key));
        let mut commit = result.commit;
        // A character that ended the word comes back unhandled: insert it after the word.
        if let (false, Key::Char(c)) = (result.handled, key) {
            commit.get_or_insert_with(String::new).push(c);
        }
        if commit.is_some() || key == Key::DeleteCandidate {
            crate::save_engine();
        }
        let s = &st.session;
        let preedit = s.is_composing().then(|| s.preedit().to_string());
        let focus = s.focus_range().map(|(a, b)| {
            let utf16 = |n: usize| s.preedit().chars().take(n).map(char::len_utf16).sum();
            (utf16(a), utf16(b))
        });
        let view = s.is_composing().then(|| View {
            // While editing word by word: the focused word's input.
            raw: s.focus_input().to_string(),
            items: s.page().iter().map(|c| c.text.clone()).collect(),
            selected: s.selected() - s.page_start(),
        });
        Output {
            commit,
            preedit,
            focus,
            view,
        }
    }

    /// Write `out` into the document in one synchronous edit session, then
    /// place the candidate window under the composition.
    fn apply(&self, ctx: &ITfContext, out: Output) -> Result<()> {
        let state = self.state.0.clone();
        let sink: ITfCompositionSink = self.to_interface();
        let ctx2 = ctx.clone();
        let Output {
            commit,
            preedit,
            focus,
            view,
        } = out;
        let anchor: Rc<RefCell<Option<RECT>>> = Rc::new(RefCell::new(None));
        let anchor2 = anchor.clone();

        let edit = move |ec: u32| -> Result<()> {
            let mut st = state.borrow_mut();
            if let Some(text) = &commit {
                match st.composition.take() {
                    Some(comp) => {
                        let range = unsafe { comp.GetRange()? };
                        unsafe {
                            display::clear(&ctx2, ec, &range);
                            range.SetText(ec, 0, &crate::wide(text))?;
                            range.Collapse(ec, TF_ANCHOR_END)?;
                            set_caret(&ctx2, ec, &range)?;
                            comp.EndComposition(ec)?;
                        }
                    }
                    None => {
                        let ins: ITfInsertAtSelection = ctx2.cast()?;
                        let range = unsafe {
                            ins.InsertTextAtSelection(ec, Default::default(), &crate::wide(text))?
                        };
                        unsafe {
                            range.Collapse(ec, TF_ANCHOR_END)?;
                            set_caret(&ctx2, ec, &range)?;
                        }
                    }
                }
            }
            match &preedit {
                Some(text) => {
                    if st.composition.is_none() {
                        let ins: ITfInsertAtSelection = ctx2.cast()?;
                        let at = unsafe { ins.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[])? };
                        let cc: ITfContextComposition = ctx2.cast()?;
                        st.composition = Some(unsafe { cc.StartComposition(ec, &at, &sink)? });
                    }
                    let comp = st.composition.as_ref().expect("composition started above");
                    let range = unsafe { comp.GetRange()? };
                    unsafe {
                        range.SetText(ec, 0, &crate::wide(text))?;
                        if let Some(atoms) = st.atoms {
                            display::mark(&ctx2, ec, &range, atoms, focus);
                        }
                        let end = range.Clone()?;
                        end.Collapse(ec, TF_ANCHOR_END)?;
                        set_caret(&ctx2, ec, &end)?;
                    }
                    *anchor2.borrow_mut() = text_rect(&ctx2, ec, &range);
                }
                None => {
                    // Nothing left to compose (Escape, last Backspace): drop the preedit.
                    if let Some(comp) = st.composition.take() {
                        unsafe {
                            let range = comp.GetRange()?;
                            display::clear(&ctx2, ec, &range);
                            range.SetText(ec, 0, &[])?;
                            comp.EndComposition(ec)?;
                        }
                    }
                }
            }
            Ok(())
        };

        let session = edit_session(Box::new(edit));
        let tid = self.state.0.borrow().client_id;
        let hr = unsafe { ctx.RequestEditSession(tid, &session, TF_ES_SYNC | TF_ES_READWRITE)? };
        hr.ok()?;

        let st = self.state.0.borrow();
        if let Some(window) = &st.window {
            match (view, *anchor.borrow()) {
                (Some(view), Some(rect)) if !view.items.is_empty() => {
                    window.show(view, st.style, rect)
                }
                _ => window.hide(),
            }
        }
        Ok(())
    }
}

unsafe fn set_caret(ctx: &ITfContext, ec: u32, range: &ITfRange) -> Result<()> {
    let sel = TF_SELECTION {
        range: ManuallyDrop::new(Some(range.clone())),
        style: TF_SELECTIONSTYLE {
            ase: TF_AE_NONE,
            fInterimChar: false.into(),
        },
    };
    let result = ctx.SetSelection(ec, std::slice::from_ref(&sel));
    drop(ManuallyDrop::into_inner(sel.range));
    result
}

/// Screen rectangle of `range`, for placing the candidate window.
fn text_rect(ctx: &ITfContext, ec: u32, range: &ITfRange) -> Option<RECT> {
    unsafe {
        let view = ctx.GetActiveView().ok()?;
        let mut rect = RECT::default();
        let mut clipped = BOOL::default();
        view.GetTextExt(ec, range, &mut rect, &mut clipped).ok()?;
        Some(rect)
    }
}

impl ITfTextInputProcessor_Impl for TextService_Impl {
    fn Activate(&self, ptim: Ref<'_, ITfThreadMgr>, tid: u32) -> Result<()> {
        let tm = ptim.ok()?;
        crate::guard(Ok(()), || self.activate(tm, tid))
    }

    fn Deactivate(&self) -> Result<()> {
        crate::guard(Ok(()), || self.deactivate())
    }
}

impl ITfTextInputProcessorEx_Impl for TextService_Impl {
    fn ActivateEx(&self, ptim: Ref<'_, ITfThreadMgr>, tid: u32, _flags: u32) -> Result<()> {
        let tm = ptim.ok()?;
        crate::guard(Ok(()), || self.activate(tm, tid))
    }
}

impl ITfKeyEventSink_Impl for TextService_Impl {
    fn OnSetFocus(&self, _foreground: BOOL) -> Result<()> {
        Ok(())
    }

    fn OnTestKeyDown(
        &self,
        pic: Ref<'_, ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Result<BOOL> {
        let ctx = pic.ok()?;
        Ok(crate::guard(false, || self.test_key(ctx, wparam, lparam)).into())
    }

    fn OnKeyDown(&self, pic: Ref<'_, ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        let ctx = pic.ok()?;
        crate::guard(Ok(false.into()), || {
            self.key_down(ctx, wparam, lparam).map(Into::into)
        })
    }

    fn OnTestKeyUp(
        &self,
        _pic: Ref<'_, ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Result<BOOL> {
        // Eat the toggle key's release only for a lone tap; OnKeyUp then
        // switches the mode.
        let tap = crate::guard(false, || {
            matches!(translate(wparam.0 as u32, lparam.0), Translated::Modifier(m) if self.is_toggle(m))
                && self.state.0.borrow().tap_alone
        });
        Ok(tap.into())
    }

    fn OnKeyUp(&self, pic: Ref<'_, ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        let ctx = pic.ok()?;
        crate::guard(Ok(false.into()), || {
            let tap = matches!(translate(wparam.0 as u32, lparam.0), Translated::Modifier(m) if self.is_toggle(m))
                && std::mem::take(&mut self.state.0.borrow_mut().tap_alone);
            if tap {
                self.toggle_up(ctx)?;
            }
            Ok(tap.into())
        })
    }

    fn OnPreservedKey(&self, _pic: Ref<'_, ITfContext>, _rguid: *const GUID) -> Result<BOOL> {
        Ok(false.into())
    }
}

impl ITfFunction_Impl for TextService_Impl {
    fn GetDisplayName(&self) -> Result<windows::core::BSTR> {
        Ok(windows::core::BSTR::from("Burmese (Phonetic) Settings"))
    }
}

/// The keyboard's "Options" / "Properties" in Windows' language settings:
/// start the settings app installed next to this DLL.
impl ITfFnConfigure_Impl for TextService_Impl {
    fn Show(&self, _parent: HWND, _langid: u16, _profile: *const GUID) -> Result<()> {
        crate::guard(Err(windows::Win32::Foundation::E_FAIL.into()), || {
            let dll = std::path::PathBuf::from(crate::dll::module_path());
            let exe = dll.with_file_name("bime-settings.exe");
            std::process::Command::new(exe)
                .spawn()
                .map(drop)
                .map_err(|_| windows::Win32::Foundation::E_FAIL.into())
        })
    }
}

/// TSF asks the text service (created again from its CLSID, registered under
/// GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER) what its underline styles look like.
impl ITfDisplayAttributeProvider_Impl for TextService_Impl {
    fn EnumDisplayAttributeInfo(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        Ok(display::enumerate())
    }

    fn GetDisplayAttributeInfo(&self, guid: *const GUID) -> Result<ITfDisplayAttributeInfo> {
        if guid.is_null() {
            return Err(windows::Win32::Foundation::E_INVALIDARG.into());
        }
        display::info_for(unsafe { &*guid })
    }
}

impl ITfCompositionSink_Impl for TextService_Impl {
    /// The app ended our composition (click elsewhere, focus change): the text
    /// shown stays in the document, so learn it and reset.
    fn OnCompositionTerminated(
        &self,
        _ecwrite: u32,
        _pcomposition: Ref<'_, ITfComposition>,
    ) -> Result<()> {
        crate::guard((), || {
            let mut st = self.state.0.borrow_mut();
            if st.session.is_composing() {
                let _ = crate::with_engine(|engine| st.session.process_key(engine, Key::Enter));
                crate::save_engine();
            }
            st.session.reset();
            st.composition = None;
            if let Some(w) = &st.window {
                w.hide();
            }
        });
        Ok(())
    }
}

pub(crate) type EditFn = Box<dyn FnOnce(u32) -> Result<()>>;

/// Wrap `f` as a TSF edit session (read or read/write, as requested).
pub(crate) fn edit_session(f: EditFn) -> ITfEditSession {
    EditSession {
        f: Sta(RefCell::new(Some(f))),
    }
    .into()
}

#[implement(ITfEditSession)]
struct EditSession {
    f: Sta<RefCell<Option<EditFn>>>,
}

impl ITfEditSession_Impl for EditSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        match self.f.0.borrow_mut().take() {
            Some(f) => crate::guard(Ok(()), || f(ec)),
            None => Ok(()),
        }
    }
}
