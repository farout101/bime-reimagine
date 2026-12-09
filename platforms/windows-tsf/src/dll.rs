//! DLL entry points: COM class factory and (un)registration with Windows.
//!
//! The installer calls `MsiRegister` / `MsiUnregister` for both the 64-bit and
//! 32-bit DLLs; `regsvr32` (DllRegisterServer) works too, for development.

use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};

use windows::core::{implement, IUnknown, Interface, Ref, Result, BOOL, GUID, HRESULT, PCWSTR};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_POINTER, HINSTANCE, S_FALSE, S_OK,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, IClassFactory, IClassFactory_Impl,
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_LOCAL_MACHINE,
    KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, ITfCategoryMgr,
    ITfInputProcessorProfileMgr, GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT, GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT, GUID_TFCAT_TIP_KEYBOARD,
};

use crate::service::TextService;
use crate::{wide, wide_z, CLSID_TEXT_SERVICE, DESCRIPTION, GUID_PROFILE, LANGID_BURMESE};

static HINST: AtomicIsize = AtomicIsize::new(0);

pub fn hinstance() -> HINSTANCE {
    HINSTANCE(HINST.load(Ordering::Relaxed) as *mut c_void)
}

#[no_mangle]
extern "system" fn DllMain(hinst: HINSTANCE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        HINST.store(hinst.0 as isize, Ordering::Relaxed);
    }
    true.into()
}

#[implement(IClassFactory)]
struct ClassFactory;

impl IClassFactory_Impl for ClassFactory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<'_, IUnknown>,
        iid: *const GUID,
        object: *mut *mut c_void,
    ) -> Result<()> {
        if object.is_null() || iid.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { *object = std::ptr::null_mut() };
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let unknown: IUnknown = TextService::new().into();
        unsafe { unknown.query(iid, object).ok() }
    }

    fn LockServer(&self, _lock: BOOL) -> Result<()> {
        Ok(())
    }
}

/// # Safety
/// Called by COM with valid pointers.
#[no_mangle]
unsafe extern "system" fn DllGetClassObject(
    clsid: *const GUID,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    if clsid.is_null() || iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    *out = std::ptr::null_mut();
    if *clsid != CLSID_TEXT_SERVICE {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = ClassFactory.into();
    factory.query(iid, out)
}

/// Stay loaded: Windows keeps input methods around for the life of the process anyway.
#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}

#[no_mangle]
extern "system" fn DllRegisterServer() -> HRESULT {
    crate::guard(
        windows::Win32::Foundation::E_UNEXPECTED,
        || match with_com(|| register(&module_path())) {
            Ok(()) => S_OK,
            Err(e) => e.code(),
        },
    )
}

#[no_mangle]
extern "system" fn DllUnregisterServer() -> HRESULT {
    crate::guard(windows::Win32::Foundation::E_UNEXPECTED, || {
        let _ = with_com(unregister);
        S_OK
    })
}

const ERROR_SUCCESS: u32 = 0;
const ERROR_INSTALL_FAILURE: u32 = 1603;

/// Windows Installer custom action. The installer runs a copy of this DLL from
/// its Binary table (deferred, elevated, in a process of the DLL's bitness)
/// and passes the *installed* DLL's path as CustomActionData, which is what
/// gets registered.
#[no_mangle]
extern "system" fn MsiRegister(install: u32) -> u32 {
    crate::guard(ERROR_INSTALL_FAILURE, || {
        let Some(path) = custom_action_data(install).filter(|p| !p.is_empty()) else {
            return ERROR_INSTALL_FAILURE;
        };
        match with_com(|| register(&path)) {
            Ok(()) => ERROR_SUCCESS,
            Err(_) => ERROR_INSTALL_FAILURE,
        }
    })
}

type MsiGetPropertyFn = unsafe extern "system" fn(u32, PCWSTR, *mut u16, *mut u32) -> u32;

/// Read the CustomActionData property. msi.dll is loaded on demand so that
/// ordinary apps loading the input method never pull it in.
fn custom_action_data(install: u32) -> Option<String> {
    unsafe {
        let msi = LoadLibraryW(windows::core::w!("msi.dll")).ok()?;
        let proc = GetProcAddress(msi, windows::core::s!("MsiGetPropertyW"))?;
        let get: MsiGetPropertyFn = std::mem::transmute(proc);
        let name = wide_z("CustomActionData");
        let mut buf = vec![0u16; 2048];
        let mut len = buf.len() as u32;
        if get(install, PCWSTR(name.as_ptr()), buf.as_mut_ptr(), &mut len) != ERROR_SUCCESS {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Windows Installer custom action run before the files are removed.
#[no_mangle]
extern "system" fn MsiUnregister(_install: u32) -> u32 {
    let _ = DllUnregisterServer();
    ERROR_SUCCESS
}

fn with_com(f: impl FnOnce() -> Result<()>) -> Result<()> {
    let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let result = f();
    if initialized {
        unsafe { CoUninitialize() };
    }
    result
}

pub(crate) fn module_path() -> String {
    let mut buf = vec![0u16; 1024];
    let n = unsafe { GetModuleFileNameW(Some(hinstance().into()), &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn clsid_key() -> String {
    format!("SOFTWARE\\Classes\\CLSID\\{{{:?}}}", CLSID_TEXT_SERVICE)
}

fn set_value(root: HKEY, path: &str, name: Option<&str>, value: &str) -> Result<()> {
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyExW(
            root,
            PCWSTR(wide_z(path).as_ptr()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        )
        .ok()?;
        let name_w = name.map(wide_z);
        let data = wide_z(value);
        let bytes = std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2);
        let result = RegSetValueExW(
            key,
            name_w
                .as_ref()
                .map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr())),
            None,
            REG_SZ,
            Some(bytes),
        )
        .ok();
        let _ = RegCloseKey(key);
        result
    }
}

fn register(dll: &str) -> Result<()> {
    let icon = std::path::Path::new(dll)
        .with_file_name("burmify.ico")
        .to_string_lossy()
        .into_owned();

    let key = clsid_key();
    set_value(HKEY_LOCAL_MACHINE, &key, None, DESCRIPTION)?;
    set_value(
        HKEY_LOCAL_MACHINE,
        &format!("{key}\\InprocServer32"),
        None,
        dll,
    )?;
    set_value(
        HKEY_LOCAL_MACHINE,
        &format!("{key}\\InprocServer32"),
        Some("ThreadingModel"),
        "Apartment",
    )?;

    unsafe {
        let profiles: ITfInputProcessorProfileMgr =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        profiles.RegisterProfile(
            &CLSID_TEXT_SERVICE,
            LANGID_BURMESE,
            &GUID_PROFILE,
            &wide(DESCRIPTION),
            &wide(&icon),
            0,
            HKL::default(),
            0,
            true,
            0,
        )?;
        let categories: ITfCategoryMgr =
            CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
        for cat in [
            GUID_TFCAT_TIP_KEYBOARD,
            GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
            GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
            GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
        ] {
            categories.RegisterCategory(&CLSID_TEXT_SERVICE, &cat, &CLSID_TEXT_SERVICE)?;
        }
    }
    Ok(())
}

fn unregister() -> Result<()> {
    unsafe {
        if let Ok(categories) =
            CoCreateInstance::<_, ITfCategoryMgr>(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)
        {
            for cat in [
                GUID_TFCAT_TIP_KEYBOARD,
                GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
                GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
                GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
            ] {
                let _ =
                    categories.UnregisterCategory(&CLSID_TEXT_SERVICE, &cat, &CLSID_TEXT_SERVICE);
            }
        }
        if let Ok(profiles) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        ) {
            let _ =
                profiles.UnregisterProfile(&CLSID_TEXT_SERVICE, LANGID_BURMESE, &GUID_PROFILE, 0);
        }
        let key = wide_z(&clsid_key());
        let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()));
    }
    Ok(())
}
