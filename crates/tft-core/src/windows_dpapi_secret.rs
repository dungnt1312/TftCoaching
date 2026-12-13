//! Encrypts a small secret (the LLM API key) for the current Windows user with DPAPI
//! (`CryptProtectData` / `CryptUnprotectData`, user scope, no prompt): the blob on disk is useless
//! to another Windows account or on another machine. The three Win32 functions are declared here
//! by hand, so `tft-core` needs no extra dependency. Other platforms have no DPAPI: the bytes pass
//! through unchanged there (the app itself only ships for Windows).

use anyhow::Result;

/// Encrypts `plain` for the current user.
pub fn protect(plain: &[u8]) -> Result<Vec<u8>> {
    imp::protect(plain)
}

/// Decrypts a blob made by `protect`. Fails for a blob of another user / machine or for garbage.
pub fn unprotect(blob: &[u8]) -> Result<Vec<u8>> {
    imp::unprotect(blob)
}

#[cfg(windows)]
mod imp {
    use anyhow::{Result, anyhow, bail};
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    /// Win32 `DATA_BLOB`.
    #[repr(C)]
    struct DataBlob {
        len: u32,
        data: *mut u8,
    }

    /// Never show a Windows dialog (the call fails instead).
    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    #[link(name = "crypt32")]
    unsafe extern "system" {
        fn CryptProtectData(data_in: *const DataBlob, description: *const u16, entropy: *const DataBlob, reserved: *mut c_void, prompt: *const c_void, flags: u32, data_out: *mut DataBlob) -> i32;
        fn CryptUnprotectData(data_in: *const DataBlob, description: *mut *mut u16, entropy: *const DataBlob, reserved: *mut c_void, prompt: *const c_void, flags: u32, data_out: *mut DataBlob) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LocalFree(mem: *mut c_void) -> *mut c_void;
    }

    fn input_blob(bytes: &[u8]) -> Result<DataBlob> {
        let len = u32::try_from(bytes.len()).map_err(|_| anyhow!("dữ liệu quá lớn để mã hóa"))?;
        // DPAPI only reads the input, the pointer is never written through.
        Ok(DataBlob { len, data: bytes.as_ptr().cast_mut() })
    }

    /// Copies the system-allocated output and frees it (zeroed first: it may hold the plain key).
    fn take_output(out: DataBlob) -> Vec<u8> {
        if out.data.is_null() {
            return Vec::new();
        }
        // SAFETY: on success DPAPI returns `len` readable + writable bytes at `data`, allocated
        // with LocalAlloc and owned by the caller, which frees them exactly once here.
        unsafe {
            let slice = std::slice::from_raw_parts_mut(out.data, out.len as usize);
            let copy = slice.to_vec();
            slice.fill(0);
            LocalFree(out.data.cast());
            copy
        }
    }

    pub fn protect(plain: &[u8]) -> Result<Vec<u8>> {
        let input = input_blob(plain)?;
        let mut out = DataBlob { len: 0, data: null_mut() };
        // SAFETY: `input` points at `plain`, alive for the whole call; `out` is a valid out-param;
        // every optional pointer is null as the API allows.
        let ok = unsafe { CryptProtectData(&input, null(), null(), null_mut(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) };
        if ok == 0 {
            bail!("Windows không mã hóa được dữ liệu (DPAPI): {}", std::io::Error::last_os_error());
        }
        Ok(take_output(out))
    }

    pub fn unprotect(blob: &[u8]) -> Result<Vec<u8>> {
        let input = input_blob(blob)?;
        let mut out = DataBlob { len: 0, data: null_mut() };
        // SAFETY: as in `protect`; the description out-pointer is null (not wanted).
        let ok = unsafe { CryptUnprotectData(&input, null_mut(), null(), null_mut(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) };
        if ok == 0 {
            bail!("Windows không giải mã được dữ liệu (DPAPI): {}", std::io::Error::last_os_error());
        }
        Ok(take_output(out))
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn protect(plain: &[u8]) -> anyhow::Result<Vec<u8>> {
        Ok(plain.to_vec())
    }

    pub fn unprotect(blob: &[u8]) -> anyhow::Result<Vec<u8>> {
        Ok(blob.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::{protect, unprotect};

    #[test]
    fn protect_then_unprotect_gives_the_secret_back() {
        let secret = "sk-dummy-khóa-thử-123".as_bytes();
        let blob = protect(secret).unwrap();
        assert_eq!(unprotect(&blob).unwrap(), secret);
        assert_eq!(unprotect(&protect(b"").unwrap()).unwrap(), b"");
    }

    #[cfg(windows)]
    #[test]
    fn the_blob_is_not_the_plain_text_and_garbage_is_refused() {
        let secret = b"sk-dummy-0123456789";
        let blob = protect(secret).unwrap();
        assert!(!blob.windows(secret.len()).any(|w| w == secret), "the key is not readable in the blob");
        assert!(unprotect(b"not a dpapi blob").is_err());
        assert!(unprotect(b"").is_err());
        let mut tampered = blob.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xff;
        assert!(unprotect(&tampered).is_err());
    }
}
