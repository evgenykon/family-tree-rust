//! C ABI для iOS-приложения (и любого другого хоста).
//!
//! `ft_load(path)` возвращает JSON-строку вида
//! `{"ok":true,"data":{...}}` или `{"ok":false,"error":"..."}`.
//! Память освобождать через `ft_free`.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

/// # Safety
/// `path` должен быть валидной NUL-терминированной строкой или NULL.
#[no_mangle]
pub unsafe extern "C" fn ft_load(path: *const c_char) -> *mut c_char {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if path.is_null() {
            return error_json("пустой путь к файлу");
        }
        let p = match CStr::from_ptr(path).to_str() {
            Ok(s) => s,
            Err(_) => return error_json("путь не в UTF-8"),
        };
        match at5::load_tree_json(Path::new(p)) {
            Ok(json) => format!("{{\"ok\":true,\"data\":{}}}", json),
            Err(e) => error_json(&e.to_string()),
        }
    }));
    match result {
        Ok(s) => to_c(s),
        Err(_) => to_c(error_json("внутренняя ошибка парсера")),
    }
}

fn error_json(msg: &str) -> String {
    let escaped = serde_json::to_string(msg).unwrap_or_else(|_| "\"error\"".into());
    format!("{{\"ok\":false,\"error\":{}}}", escaped)
}

fn to_c(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(c) => c.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// # Safety
/// `ptr` должен быть получен из `ft_load` и ещё не освобождён.
#[no_mangle]
pub unsafe extern "C" fn ft_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}

/// Версия библиотеки (для отладки).
#[no_mangle]
pub extern "C" fn ft_version() -> *const c_char {
    static VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "\0");
    VERSION.as_ptr() as *const c_char
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_path_is_error() {
        let res = unsafe { ft_load(std::ptr::null()) };
        let s = unsafe { CStr::from_ptr(res).to_string_lossy().to_string() };
        unsafe { ft_free(res) };
        assert!(s.contains("\"ok\":false"));
    }
}
