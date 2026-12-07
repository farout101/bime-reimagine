/* COM check of the Windows text service DLL, run under Wine in CI (no Windows
 * runner): create it from its CLSID like TSF does and query its display
 * attributes (the underline styles, src/display.rs).
 *   x86_64-w64-mingw32-gcc -o t.exe windows-com-test.c -lole32 -loleaut32 -luuid
 *   wine64 t.exe burmese_ime_tsf.dll
 */
#define COBJMACROS
#define INITGUID
#include <windows.h>
#include <msctf.h>
#include <stdio.h>
DEFINE_GUID(CLSID_SVC, 0x4B12B5DC,0xEA9E,0x49DD,0x91,0xE4,0xB5,0x03,0xFB,0xA3,0x09,0xBD);
DEFINE_GUID(G_INPUT, 0x6D1C3F2A,0x95B4,0x4E8E,0x9A,0x57,0x2C,0x0F,0x7B,0x1E,0x4D,0x11);
DEFINE_GUID(G_FOCUS, 0x6D1C3F2A,0x95B4,0x4E8E,0x9A,0x57,0x2C,0x0F,0x7B,0x1E,0x4D,0x12);
/* MinGW's msctf.h lacks ITfDisplayAttributeProvider: declare it. */
DEFINE_GUID(IID_DAP, 0xfee47777,0x163c,0x4769,0x99,0x6a,0x6e,0x9c,0x50,0xad,0x8f,0x54);
typedef struct DAP DAP;
typedef struct {
  HRESULT (STDMETHODCALLTYPE *QueryInterface)(DAP*, REFIID, void**);
  ULONG (STDMETHODCALLTYPE *AddRef)(DAP*);
  ULONG (STDMETHODCALLTYPE *Release)(DAP*);
  HRESULT (STDMETHODCALLTYPE *EnumDisplayAttributeInfo)(DAP*, IEnumTfDisplayAttributeInfo**);
  HRESULT (STDMETHODCALLTYPE *GetDisplayAttributeInfo)(DAP*, REFGUID, ITfDisplayAttributeInfo**);
} DAPVtbl;
struct DAP { const DAPVtbl *lpVtbl; };
#define ITfDisplayAttributeProvider DAP
#define IID_ITfDisplayAttributeProvider IID_DAP
#define ITfDisplayAttributeProvider_EnumDisplayAttributeInfo(p, e) (p)->lpVtbl->EnumDisplayAttributeInfo(p, e)
#define ITfDisplayAttributeProvider_GetDisplayAttributeInfo(p, g, i) (p)->lpVtbl->GetDisplayAttributeInfo(p, g, i)
#define ITfDisplayAttributeProvider_Release(p) (p)->lpVtbl->Release(p)
typedef HRESULT (WINAPI *GCO)(REFCLSID, REFIID, void**);
int fails = 0;
#define CHECK(c, ...) do { if (c) printf("ok   " __VA_ARGS__); else { printf("FAIL " __VA_ARGS__); fails++; } printf("\n"); } while (0)
int main(int argc, char **argv) {
  CoInitialize(NULL);
  HMODULE dll = LoadLibraryA(argv[1]);
  CHECK(dll != NULL, "LoadLibrary %s", argv[1]); if (!dll) return 1;
  GCO gco = (GCO)GetProcAddress(dll, "DllGetClassObject");
  IClassFactory *cf = NULL;
  HRESULT hr = gco(&CLSID_SVC, &IID_IClassFactory, (void**)&cf);
  CHECK(hr == S_OK, "DllGetClassObject 0x%08lx", hr);
  ITfDisplayAttributeProvider *p = NULL;
  hr = IClassFactory_CreateInstance(cf, NULL, &IID_ITfDisplayAttributeProvider, (void**)&p);
  CHECK(hr == S_OK && p, "CreateInstance as ITfDisplayAttributeProvider 0x%08lx", hr);
  ITfTextInputProcessor *tip = NULL;
  hr = IUnknown_QueryInterface((IUnknown*)p, &IID_ITfTextInputProcessor, (void**)&tip);
  CHECK(hr == S_OK, "same object is the text service 0x%08lx", hr);
  IEnumTfDisplayAttributeInfo *en = NULL;
  hr = ITfDisplayAttributeProvider_EnumDisplayAttributeInfo(p, &en);
  CHECK(hr == S_OK && en, "EnumDisplayAttributeInfo 0x%08lx", hr);
  ITfDisplayAttributeInfo *arr[4] = {0}; ULONG got = 99;
  hr = IEnumTfDisplayAttributeInfo_Next(en, 4, arr, &got);
  CHECK(hr == S_FALSE && got == 2, "Next(4) -> S_FALSE, 2 fetched (hr 0x%08lx, got %lu)", hr, got);
  for (ULONG i = 0; i < got; i++) {
    GUID g; BSTR d = NULL; TF_DISPLAYATTRIBUTE da; memset(&da, 0xCC, sizeof da);
    ITfDisplayAttributeInfo_GetGUID(arr[i], &g);
    ITfDisplayAttributeInfo_GetDescription(arr[i], &d);
    hr = ITfDisplayAttributeInfo_GetAttributeInfo(arr[i], &da);
    CHECK(hr == S_OK && da.lsStyle == TF_LS_SOLID && da.crText.type == TF_CT_NONE && da.crBk.type == TF_CT_NONE,
          "attr %lu %s: %ls, line style %d, bold %d, attr %d", i,
          IsEqualGUID(&g, i ? &G_FOCUS : &G_INPUT) ? "guid ok" : "WRONG GUID", d, da.lsStyle, da.fBoldLine, da.bAttr);
    SysFreeString(d); ITfDisplayAttributeInfo_Release(arr[i]);
  }
  hr = IEnumTfDisplayAttributeInfo_Reset(en);
  got = 0; hr = IEnumTfDisplayAttributeInfo_Next(en, 1, arr, &got);
  CHECK(hr == S_OK && got == 1, "Reset then Next(1) -> S_OK"); if (got) ITfDisplayAttributeInfo_Release(arr[0]);
  hr = IEnumTfDisplayAttributeInfo_Skip(en, 5);
  CHECK(hr == S_FALSE, "Skip past end -> S_FALSE (0x%08lx)", hr);
  ITfDisplayAttributeInfo *one = NULL;
  hr = ITfDisplayAttributeProvider_GetDisplayAttributeInfo(p, &G_FOCUS, &one);
  CHECK(hr == S_OK && one, "GetDisplayAttributeInfo(focus)");
  TF_DISPLAYATTRIBUTE da; ITfDisplayAttributeInfo_GetAttributeInfo(one, &da);
  CHECK(da.fBoldLine && da.bAttr == TF_ATTR_TARGET_CONVERTED, "focus is a bold target underline");
  ITfDisplayAttributeInfo *none = NULL;
  hr = ITfDisplayAttributeProvider_GetDisplayAttributeInfo(p, &CLSID_SVC, &none);
  CHECK(hr == E_INVALIDARG && !none, "unknown GUID -> E_INVALIDARG (0x%08lx)", hr);
  ITfDisplayAttributeInfo_Release(one);
  IEnumTfDisplayAttributeInfo_Release(en);
  ITfTextInputProcessor_Release(tip);
  ITfDisplayAttributeProvider_Release(p);
  IClassFactory_Release(cf);
  printf(fails ? "%d FAILED\n" : "all display attribute checks passed\n", fails);
  return fails != 0;
}
