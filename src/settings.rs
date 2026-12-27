//! Per-user preferences. Startup registration changes only on a menu command.
use std::{env, io, mem::size_of_val, os::windows::ffi::OsStrExt, ptr::null_mut};
use windows_sys::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
        System::Registry::*,
    },
};
const PREFS: PCWSTR = w!("Software\\AIgotchi");
#[cfg(not(test))]
const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
#[cfg(not(test))]
const APP: PCWSTR = w!("AIgotchi");

// Tests never read or write the Windows login list.
#[cfg(test)]
const RUN: PCWSTR = w!("Software");
#[cfg(test)]
const APP: PCWSTR = w!("AIgotchi_Startup_Roundtrip_Test");

fn string_value(key: PCWSTR, name: PCWSTR) -> io::Result<Option<Vec<u16>>> {
    let mut value = [0u16; 512];
    let mut size = size_of_val(&value) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_SZ,
            null_mut(),
            value.as_mut_ptr().cast(),
            &mut size,
        )
    };
    match status {
        ERROR_FILE_NOT_FOUND => Ok(None),
        ERROR_SUCCESS => Ok(Some(
            value[..(size as usize / 2).saturating_sub(1)].to_vec(),
        )),
        _ => Err(io::Error::from_raw_os_error(status as i32)),
    }
}
fn set_value(key: PCWSTR, name: PCWSTR, mut value: Vec<u16>) -> io::Result<()> {
    value.push(0);
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            REG_SZ,
            value.as_ptr().cast(),
            size_of_val(value.as_slice()) as u32,
        )
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}
fn command(path: &std::path::Path) -> io::Result<Vec<u16>> {
    let mut result = vec![b'"' as u16];
    result.extend(path.as_os_str().encode_wide());
    result.push(b'"' as u16);
    if result.len() >= 260 {
        return Err(io::Error::new(io::ErrorKind::InvalidInput,"Слишком длинный путь к программе. Переместите AIgotchi в папку с более коротким путём."));
    }
    Ok(result)
}
pub fn startup() -> io::Result<bool> {
    let Some(saved) = string_value(RUN, APP)? else {
        return Ok(false);
    };
    Ok(saved == command(&env::current_exe()?)?)
}
pub fn toggle_startup() -> io::Result<()> {
    if startup()? {
        let code = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, APP) };
        if code != ERROR_SUCCESS && code != ERROR_FILE_NOT_FOUND {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
        Ok(())
    } else {
        set_value(RUN, APP, command(&env::current_exe()?)?)
    }
}
pub fn load() -> (usize, bool) {
    let get = |name| {
        string_value(PREFS, name)
            .ok()
            .flatten()
            .map(|v| String::from_utf16_lossy(&v))
    };
    let name = get(w!("Pet")).unwrap_or_default();
    let index = aigotchi::sprites::PETS
        .iter()
        .position(|p| p.name == name)
        .unwrap_or(0);
    (index, get(w!("Roam")).as_deref() != Some("0"))
}
pub fn save(selected: usize, roam: bool) -> io::Result<()> {
    set_value(
        PREFS,
        w!("Pet"),
        aigotchi::sprites::PETS[selected]
            .name
            .encode_utf16()
            .collect(),
    )?;
    set_value(
        PREFS,
        w!("Roam"),
        vec![u16::from(if roam { b'1' } else { b'0' })],
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn toggles_a_temporary_test_value_only() {
        assert!(string_value(RUN, APP).unwrap().is_none());
        toggle_startup().unwrap();
        let enabled = startup();
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, APP) };
        assert_eq!(status, ERROR_SUCCESS);
        assert!(enabled.unwrap());
        assert!(!startup().unwrap());
        toggle_startup().unwrap();
        toggle_startup().unwrap();
        assert!(string_value(RUN, APP).unwrap().is_none());
    }
    #[test]
    fn quoted_unicode_path() {
        let p = r"C:\Питомцы на столе\AIgotchi.exe";
        assert_eq!(
            String::from_utf16(&command(std::path::Path::new(p)).unwrap()).unwrap(),
            format!("\"{p}\"")
        );
    }
    #[test]
    fn refuses_truncated_path() {
        assert!(command(std::path::Path::new(&"a".repeat(265))).is_err());
    }
}
