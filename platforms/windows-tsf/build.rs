// 32-bit Windows decorates stdcall exports (_DllGetClassObject@12); the
// linker maps them back to the plain names COM looks up. Say so explicitly.
fn main() {
    if std::env::var("TARGET").as_deref() == Ok("i686-pc-windows-gnu") {
        println!("cargo:rustc-link-arg=-Wl,--enable-stdcall-fixup");
    }
}
