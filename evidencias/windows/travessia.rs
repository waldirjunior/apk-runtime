#![crate_type = "lib"]
#![no_std]
unsafe extern "C" { fn GetTickCount64() -> u64; fn SetEvent(h: *mut u8) -> i32; }
/// Função que uma .so do APK chama (System V) e que chama o Windows (Win64).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn do_app_para_o_windows(a: *mut u8, b: u64) -> u64 { unsafe { SetEvent(a); GetTickCount64() + b } }
/// Função que o Windows chama (Win64) e que chama a .so (System V).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn do_windows_para_o_app(f: unsafe extern "sysv64" fn(u64, f64) -> u64, x: u64, y: f64) -> u64 { unsafe { f(x, y) + 1 } }
