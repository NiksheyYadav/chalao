//! API keys in Windows Credential Manager (generic credentials, per-user,
//! encrypted by DPAPI). Target name: `Chalao/<name>`.

use chalao_core::secrets::SecretStore;
use windows::core::PWSTR;
use windows::Win32::Security::Credentials::*;

pub struct CredStore;

fn target(name: &str) -> Vec<u16> {
    format!("Chalao/{name}\0").encode_utf16().collect()
}

impl SecretStore for CredStore {
    fn get(&self, name: &str) -> Option<String> {
        let mut t = target(name);
        let mut out: *mut CREDENTIALW = std::ptr::null_mut();
        unsafe {
            CredReadW(windows::core::PCWSTR(t.as_mut_ptr()), CRED_TYPE_GENERIC, None, &mut out).ok()?;
            let c = &*out;
            let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
            let s = String::from_utf8(bytes.to_vec()).ok();
            CredFree(out as *const _);
            s.filter(|v| !v.is_empty())
        }
    }

    fn set(&self, name: &str, value: &str) -> Result<(), String> {
        let mut t = target(name);
        let mut blob = value.as_bytes().to_vec();
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(t.as_mut_ptr()),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        unsafe { CredWriteW(&cred, 0).map_err(|e| format!("Credential Manager write failed: {e}")) }
    }

    fn delete(&self, name: &str) -> Result<(), String> {
        let mut t = target(name);
        unsafe { CredDeleteW(windows::core::PCWSTR(t.as_mut_ptr()), CRED_TYPE_GENERIC, None).map_err(|e| format!("Credential Manager delete failed: {e}")) }
    }
}
