//! Display attributes: how the unfinished text looks inside the app.
//!
//! TSF lets a text service describe styles ("display attributes") and mark
//! ranges of its composition with them; the app draws them. Two are used:
//!
//! * **input**: the whole unfinished text, thin solid underline;
//! * **focus**: while editing word by word (← / →), the focused word, thick
//!   underline (what Windows' own Japanese/Chinese IMEs use for the part being
//!   converted).
//!
//! Colours are left to the app (`TF_CT_NONE`), so they suit light and dark themes.

use std::cell::Cell;

use windows::core::{implement, Result, BSTR, GUID};
use windows::Win32::Foundation::{E_INVALIDARG, E_NOTIMPL, S_FALSE};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::TextServices::{
    IEnumTfDisplayAttributeInfo, IEnumTfDisplayAttributeInfo_Impl, ITfCategoryMgr, ITfContext,
    ITfDisplayAttributeInfo, ITfDisplayAttributeInfo_Impl, ITfRange, TfAnchor, GUID_PROP_ATTRIBUTE,
    TF_ANCHOR_START, TF_ATTR_CONVERTED, TF_ATTR_TARGET_CONVERTED, TF_DA_ATTR_INFO, TF_DA_COLOR,
    TF_DA_LINESTYLE, TF_DISPLAYATTRIBUTE, TF_LS_SOLID,
};

use crate::Sta;

pub const GUID_ATTR_INPUT: GUID = GUID::from_u128(0x6D1C3F2A_95B4_4E8E_9A57_2C0F7B1E4D11);
pub const GUID_ATTR_FOCUS: GUID = GUID::from_u128(0x6D1C3F2A_95B4_4E8E_9A57_2C0F7B1E4D12);

struct Attr {
    guid: GUID,
    description: &'static str,
    bold: bool,
    kind: TF_DA_ATTR_INFO,
}

static ATTRS: [Attr; 2] = [
    Attr {
        guid: GUID_ATTR_INPUT,
        description: "Burmese (Phonetic): unfinished text",
        bold: false,
        kind: TF_ATTR_CONVERTED,
    },
    Attr {
        guid: GUID_ATTR_FOCUS,
        description: "Burmese (Phonetic): word being edited",
        bold: true,
        kind: TF_ATTR_TARGET_CONVERTED,
    },
];

fn attribute(a: &Attr) -> TF_DISPLAYATTRIBUTE {
    TF_DISPLAYATTRIBUTE {
        crText: TF_DA_COLOR::default(),
        crBk: TF_DA_COLOR::default(),
        lsStyle: TF_DA_LINESTYLE(TF_LS_SOLID.0),
        fBoldLine: a.bold.into(),
        crLine: TF_DA_COLOR::default(),
        bAttr: a.kind,
    }
}

/// `ITfDisplayAttributeProvider::GetDisplayAttributeInfo`.
pub fn info_for(guid: &GUID) -> Result<ITfDisplayAttributeInfo> {
    ATTRS
        .iter()
        .position(|a| a.guid == *guid)
        .map(|index| AttrInfo { index }.into())
        .ok_or_else(|| E_INVALIDARG.into())
}

/// `ITfDisplayAttributeProvider::EnumDisplayAttributeInfo`.
pub fn enumerate() -> IEnumTfDisplayAttributeInfo {
    AttrEnum {
        pos: Sta(Cell::new(0)),
    }
    .into()
}

#[implement(ITfDisplayAttributeInfo)]
struct AttrInfo {
    index: usize,
}

impl ITfDisplayAttributeInfo_Impl for AttrInfo_Impl {
    fn GetGUID(&self) -> Result<GUID> {
        Ok(ATTRS[self.index].guid)
    }

    fn GetDescription(&self) -> Result<BSTR> {
        Ok(BSTR::from(ATTRS[self.index].description))
    }

    fn GetAttributeInfo(&self, pda: *mut TF_DISPLAYATTRIBUTE) -> Result<()> {
        if pda.is_null() {
            return Err(E_INVALIDARG.into());
        }
        unsafe { pda.write(attribute(&ATTRS[self.index])) };
        Ok(())
    }

    fn SetAttributeInfo(&self, _pda: *const TF_DISPLAYATTRIBUTE) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn Reset(&self) -> Result<()> {
        Ok(())
    }
}

#[implement(IEnumTfDisplayAttributeInfo)]
struct AttrEnum {
    pos: Sta<Cell<usize>>,
}

impl IEnumTfDisplayAttributeInfo_Impl for AttrEnum_Impl {
    fn Clone(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        Ok(AttrEnum {
            pos: Sta(Cell::new(self.pos.0.get())),
        }
        .into())
    }

    fn Next(
        &self,
        ulcount: u32,
        rginfo: *mut Option<ITfDisplayAttributeInfo>,
        pcfetched: *mut u32,
    ) -> Result<()> {
        if rginfo.is_null() {
            return Err(E_INVALIDARG.into());
        }
        let mut fetched = 0;
        while fetched < ulcount as usize && self.pos.0.get() < ATTRS.len() {
            let info: ITfDisplayAttributeInfo = AttrInfo {
                index: self.pos.0.get(),
            }
            .into();
            unsafe { rginfo.add(fetched).write(Some(info)) };
            fetched += 1;
            self.pos.0.set(self.pos.0.get() + 1);
        }
        if !pcfetched.is_null() {
            unsafe { pcfetched.write(fetched as u32) };
        }
        if fetched == ulcount as usize {
            Ok(())
        } else {
            Err(S_FALSE.into())
        }
    }

    fn Reset(&self) -> Result<()> {
        self.pos.0.set(0);
        Ok(())
    }

    fn Skip(&self, ulcount: u32) -> Result<()> {
        let next = self.pos.0.get() + ulcount as usize;
        self.pos.0.set(next.min(ATTRS.len()));
        if next <= ATTRS.len() {
            Ok(())
        } else {
            Err(S_FALSE.into())
        }
    }
}

/// TSF's atoms for the two attributes, registered once per activation.
#[derive(Clone, Copy, Default)]
pub struct Atoms {
    input: i32,
    focus: i32,
}

impl Atoms {
    pub fn register() -> Option<Atoms> {
        unsafe {
            let mgr: ITfCategoryMgr = windows::Win32::System::Com::CoCreateInstance(
                &windows::Win32::UI::TextServices::CLSID_TF_CategoryMgr,
                None,
                windows::Win32::System::Com::CLSCTX_INPROC_SERVER,
            )
            .ok()?;
            Some(Atoms {
                input: mgr.RegisterGUID(&GUID_ATTR_INPUT).ok()? as i32,
                focus: mgr.RegisterGUID(&GUID_ATTR_FOCUS).ok()? as i32,
            })
        }
    }
}

fn atom_value(atom: i32) -> VARIANT {
    let mut v = VARIANT::default();
    unsafe {
        let inner = &mut *v.Anonymous.Anonymous;
        inner.vt = VT_I4;
        inner.Anonymous.lVal = atom;
    }
    v
}

/// Mark the composition `range` as unfinished text and, if given, the UTF-16
/// span `focus` inside it as the word being edited. Best effort: an app that
/// doesn't support display attributes just shows plain text.
///
/// # Safety
/// `ec` must be a read/write edit cookie for `ctx`, and `range` a range in it.
pub unsafe fn mark(
    ctx: &ITfContext,
    ec: u32,
    range: &ITfRange,
    atoms: Atoms,
    focus: Option<(usize, usize)>,
) {
    let Ok(prop) = ctx.GetProperty(&GUID_PROP_ATTRIBUTE) else {
        return;
    };
    let _ = prop.Clear(ec, range);
    let _ = prop.SetValue(ec, range, &atom_value(atoms.input));
    let Some((start, end)) = focus else { return };
    let Ok(sub) = range.Clone() else { return };
    let mut moved = 0;
    let anchor: TfAnchor = TF_ANCHOR_START;
    if sub.Collapse(ec, anchor).is_ok()
        && sub
            .ShiftEnd(ec, end as i32, &mut moved, std::ptr::null())
            .is_ok()
        && sub
            .ShiftStart(ec, start as i32, &mut moved, std::ptr::null())
            .is_ok()
    {
        let _ = prop.SetValue(ec, &sub, &atom_value(atoms.focus));
    }
}

/// Remove our attributes from `range` (before the text is committed).
///
/// # Safety
/// As for [`mark`].
pub unsafe fn clear(ctx: &ITfContext, ec: u32, range: &ITfRange) {
    if let Ok(prop) = ctx.GetProperty(&GUID_PROP_ATTRIBUTE) {
        let _ = prop.Clear(ec, range);
    }
}
