//! kirigami for the browser: a small C ABI over `kirigami_engine`, used by
//! the website playground (`site/`). No wasm-bindgen; JavaScript calls:
//!
//! 1. `alloc(len)` for the file name and for the source, and writes UTF-8
//!    into both buffers;
//! 2. `lint(name_ptr, name_len, src_ptr, src_len, profile, fix)`; both
//!    buffers are freed by this call;
//! 3. reads `result_len()` bytes at the returned pointer: a JSON document
//!    (see [`lint_json`]); then `dealloc(result, result_len())`.
//!
//! `rules()` takes no input and returns the rule catalog (see
//! [`rules_json`]). The engine does no I/O for a single file, so nothing
//! else is needed. A panic aborts the instance (wasm32 has no unwinding);
//! the page then starts a new one.

use kirigami_engine::{Config, Format, Input, Profile, Report, check, fix, render, summary};
use serde_json::{Value, json};
use std::cell::Cell;

thread_local! {
    static RESULT_LEN: Cell<usize> = const { Cell::new(0) };
}

fn diagnostics(report: &Report) -> Vec<Value> {
    report
        .diagnostics
        .iter()
        .map(|d| {
            json!({
                "rule": d.rule,
                "severity": d.severity.as_str(),
                "message": d.message,
                // 1-based; columns in UTF-16 code units, as in JavaScript
                "line": d.start.line,
                "column": d.start.column,
                "endLine": d.end.line,
                "endColumn": d.end.column,
                "start": d.span.start,
                "end": d.span.end,
                "fix": d.fix.as_ref().map(|f| json!({"title": f.title, "safe": f.safe})),
            })
        })
        .collect()
}

/// The profile for its number: 0 `recommended`, 1 `clean`, anything else
/// `all`.
pub fn profile_of(n: u32) -> Profile {
    match n {
        0 => Profile::Recommended,
        1 => Profile::Clean,
        _ => Profile::All,
    }
}

/// Lints one file with a built-in profile and returns, as JSON:
/// `{profile, rules, diagnostics: [{rule, severity, message, line, column,
/// endLine, endColumn, start, end, fix}], summary, outputs: {pretty,
/// compact, json, sarif}, fixed}`. Lines and columns are 1-based, `start`
/// and `end` byte offsets into the normalized text. With `with_fix`, the
/// safe fixes are applied as by `kirigami fix`: `fixed` is the new text
/// (or `null` if nothing changed), `applied` the number of fixes, and the
/// diagnostics are those that remain.
pub fn lint_json(name: &str, source: &str, profile: Profile, with_fix: bool) -> String {
    let toml = format!("extends = \"{}\"", profile.as_str());
    let config = match Config::from_toml(&toml, ".") {
        Ok(c) => c,
        Err(e) => return json!({"error": e.to_string()}).to_string(),
    };
    let input = Input::new(name, source.as_bytes().to_vec());
    let (report, fixed, applied) = if with_fix {
        let outcome = fix(&config, vec![input]);
        let applied = outcome.applied();
        let fixed = outcome
            .files
            .first()
            .map(|f| String::from_utf8_lossy(&f.fixed).into_owned());
        (outcome.report, fixed, applied)
    } else {
        (check(&config, vec![input]), None, 0)
    };
    let outputs: serde_json::Map<String, Value> =
        [Format::Pretty, Format::Compact, Format::Json, Format::Sarif]
            .iter()
            .map(|f| {
                (
                    f.as_str().to_string(),
                    Value::from(render(*f, &report, &config, false)),
                )
            })
            .collect();
    json!({
        "profile": profile.as_str(),
        "rules": config.rules.len(),
        "diagnostics": diagnostics(&report),
        "summary": summary(&report),
        "outputs": outputs,
        "fixed": fixed,
        "applied": applied,
    })
    .to_string()
}

/// The rule catalog as JSON: `{version, rules: [{id, title, group,
/// severity, description, profiles}]}`.
pub fn rules_json() -> String {
    let rules: Vec<Value> = kirigami_rules::all()
        .iter()
        .map(|e| {
            let m = e.meta;
            let profiles: Vec<&str> = Profile::ALL
                .iter()
                .filter(|p| p.rules().contains_key(m.id))
                .map(|p| p.as_str())
                .collect();
            json!({
                "id": m.id,
                "title": m.title,
                "group": m.group.as_str(),
                "severity": m.severity.as_str(),
                "description": m.description,
                "profiles": profiles,
            })
        })
        .collect();
    json!({"version": env!("CARGO_PKG_VERSION"), "rules": rules}).to_string()
}

fn give(out: String) -> *mut u8 {
    let mut bytes = out.into_bytes().into_boxed_slice();
    RESULT_LEN.with(|l| l.set(bytes.len()));
    let ptr = bytes.as_mut_ptr();
    std::mem::forget(bytes);
    ptr
}

/// Takes back a buffer from [`alloc`] as text.
///
/// # Safety
/// `ptr` and `len` must come from one call of [`alloc`].
unsafe fn take(ptr: *mut u8, len: usize) -> String {
    // SAFETY: the caller passes a buffer from `alloc`, which leaks a boxed
    // slice of exactly `len` bytes.
    let bytes = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
    String::from_utf8_lossy(&bytes).into_owned()
}

/// A buffer of `len` bytes for JavaScript to write into.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut buf = vec![0u8; len].into_boxed_slice();
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// Frees a buffer from [`alloc`] or a result.
///
/// # Safety
/// `ptr` and `len` must come from [`alloc`] or from a result and its
/// [`result_len`], and the buffer must not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    // SAFETY: see above.
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) });
}

/// The length of the last result.
#[unsafe(no_mangle)]
pub extern "C" fn result_len() -> usize {
    RESULT_LEN.with(|l| l.get())
}

/// See [`lint_json`]; `profile` as in [`profile_of`], `with_fix` non-zero
/// for `kirigami fix`.
///
/// # Safety
/// Both buffers must come from [`alloc`] with these lengths; they are freed
/// here.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lint(
    name_ptr: *mut u8,
    name_len: usize,
    src_ptr: *mut u8,
    src_len: usize,
    profile: u32,
    with_fix: u32,
) -> *mut u8 {
    // SAFETY: see above.
    let name = unsafe { take(name_ptr, name_len) };
    // SAFETY: see above.
    let source = unsafe { take(src_ptr, src_len) };
    give(lint_json(
        &name,
        &source,
        profile_of(profile),
        with_fix != 0,
    ))
}

/// See [`rules_json`].
#[unsafe(no_mangle)]
pub extern "C" fn rules() -> *mut u8 {
    give(rules_json())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lints_with_each_profile() {
        let src = "REPORT zfoo.\nDATA foo TYPE i.\nIF foo EQ 1.\nENDIF.\n";
        for p in Profile::ALL {
            let v: Value =
                serde_json::from_str(&lint_json("zfoo.prog.abap", src, *p, false)).unwrap();
            assert_eq!(v["profile"], p.as_str());
            assert!(v["outputs"]["sarif"].as_str().unwrap().contains("2.1.0"));
        }
    }

    #[test]
    fn reports_parser_errors() {
        let v: Value = serde_json::from_str(&lint_json(
            "zfoo.prog.abap",
            "DATA foo TYPE.\n",
            Profile::Recommended,
            false,
        ))
        .unwrap();
        assert_eq!(v["diagnostics"][0]["rule"], "parser_error");
        assert_eq!(v["diagnostics"][0]["line"], 1);
    }

    #[test]
    fn catalog_lists_every_rule() {
        let v: Value = serde_json::from_str(&rules_json()).unwrap();
        assert_eq!(
            v["rules"].as_array().unwrap().len(),
            kirigami_rules::all().len()
        );
    }
}
