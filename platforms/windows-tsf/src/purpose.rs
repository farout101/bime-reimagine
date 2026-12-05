//! What kind of field has focus: password fields get no input method at all,
//! private fields (InPrivate / incognito) convert but never learn.
//!
//! Windows reports this two ways, and both are checked:
//! * context compartments: `GUID_COMPARTMENT_KEYBOARD_DISABLED` (set for
//!   classic password edit boxes) and `GUID_COMPARTMENT_EMPTYCONTEXT`;
//! * the field's input scope (`GUID_PROP_INPUTSCOPE`): password and PIN
//!   scopes, and `IS_PRIVATE`.
//!
//! Anything that fails to answer is treated as an ordinary field.

use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::rc::Rc;

use burmese_ime_core::Purpose;
use windows::core::{Interface, GUID};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Variant::{VariantClear, VARIANT, VT_I4, VT_UNKNOWN};
use windows::Win32::UI::TextServices::{
    ITfCompartmentMgr, ITfContext, ITfInputScope, InputScope, GUID_COMPARTMENT_EMPTYCONTEXT,
    GUID_COMPARTMENT_KEYBOARD_DISABLED, GUID_PROP_INPUTSCOPE, IS_ALPHANUMERIC_PIN,
    IS_ALPHANUMERIC_PIN_SET, IS_NUMERIC_PASSWORD, IS_NUMERIC_PIN, IS_PASSWORD, IS_PRIVATE,
    TF_DEFAULT_SELECTION, TF_ES_READ, TF_ES_SYNC, TF_SELECTION,
};

const PASSWORD_SCOPES: [InputScope; 5] = [
    IS_PASSWORD,
    IS_NUMERIC_PASSWORD,
    IS_NUMERIC_PIN,
    IS_ALPHANUMERIC_PIN,
    IS_ALPHANUMERIC_PIN_SET,
];

pub fn detect(ctx: &ITfContext, client_id: u32) -> Purpose {
    if compartment_on(ctx, &GUID_COMPARTMENT_KEYBOARD_DISABLED)
        || compartment_on(ctx, &GUID_COMPARTMENT_EMPTYCONTEXT)
    {
        return Purpose::Password;
    }
    let scopes = input_scopes(ctx, client_id);
    if scopes.iter().any(|s| PASSWORD_SCOPES.contains(s)) {
        Purpose::Password
    } else if scopes.contains(&IS_PRIVATE) {
        Purpose::Private
    } else {
        Purpose::Normal
    }
}

/// A context compartment holding a non-zero number.
fn compartment_on(ctx: &ITfContext, guid: &GUID) -> bool {
    let Ok(mgr) = ctx.cast::<ITfCompartmentMgr>() else {
        return false;
    };
    unsafe {
        let Ok(compartment) = mgr.GetCompartment(guid) else {
            return false;
        };
        let Ok(mut value) = compartment.GetValue() else {
            return false;
        };
        let inner = &value.Anonymous.Anonymous;
        let on = inner.vt == VT_I4 && inner.Anonymous.lVal != 0;
        let _ = VariantClear(&mut value);
        on
    }
}

/// The input scopes of the text at the selection, read in a synchronous
/// read-only edit session.
fn input_scopes(ctx: &ITfContext, client_id: u32) -> Vec<InputScope> {
    let found: Rc<RefCell<Vec<InputScope>>> = Rc::default();
    let out = found.clone();
    let ctx2 = ctx.clone();
    let read = move |ec: u32| unsafe {
        let mut sel = [TF_SELECTION::default()];
        let mut fetched = 0;
        ctx2.GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut fetched)?;
        let [sel] = sel;
        let Some(range) = ManuallyDrop::into_inner(sel.range) else {
            return Ok(());
        };
        if fetched == 0 {
            return Ok(());
        }
        let prop = ctx2.GetProperty(&GUID_PROP_INPUTSCOPE)?;
        let mut value: VARIANT = prop.GetValue(ec, &range)?;
        let inner = &value.Anonymous.Anonymous;
        if inner.vt == VT_UNKNOWN {
            if let Some(scope) = inner
                .Anonymous
                .punkVal
                .as_ref()
                .and_then(|u| u.cast::<ITfInputScope>().ok())
            {
                let mut ptr = std::ptr::null_mut();
                let mut count = 0u32;
                if scope.GetInputScopes(&mut ptr, &mut count).is_ok() && !ptr.is_null() {
                    out.borrow_mut()
                        .extend_from_slice(std::slice::from_raw_parts(ptr, count as usize));
                    CoTaskMemFree(Some(ptr as *const _));
                }
            }
        }
        let _ = VariantClear(&mut value);
        Ok(())
    };
    let session = crate::service::edit_session(Box::new(read));
    let ok = unsafe { ctx.RequestEditSession(client_id, &session, TF_ES_SYNC | TF_ES_READ) }
        .is_ok_and(|hr| hr.is_ok());
    if !ok {
        return Vec::new();
    }
    found.take()
}
