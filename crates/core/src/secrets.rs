use std::collections::HashMap;
use std::sync::Mutex;

/// API-key storage. Windows backend = Credential Manager. Keys never go in
/// config files or logs.
pub trait SecretStore: Send + Sync {
    fn get(&self, name: &str) -> Option<String>;
    fn set(&self, name: &str, value: &str) -> Result<(), String>;
    fn delete(&self, name: &str) -> Result<(), String>;
}

/// Read-only fallback: `CHALAO_KEY_<NAME>` environment variable (dev/CI/Linux).
pub struct EnvStore;
impl SecretStore for EnvStore {
    fn get(&self, name: &str) -> Option<String> {
        std::env::var(format!("CHALAO_KEY_{}", name.to_uppercase())).ok().filter(|v| !v.is_empty())
    }
    fn set(&self, _: &str, _: &str) -> Result<(), String> {
        Err("environment store is read-only; set CHALAO_KEY_<NAME> yourself".into())
    }
    fn delete(&self, _: &str) -> Result<(), String> {
        Err("environment store is read-only".into())
    }
}

#[derive(Default)]
pub struct MemStore(Mutex<HashMap<String, String>>);
impl SecretStore for MemStore {
    fn get(&self, name: &str) -> Option<String> {
        self.0.lock().unwrap().get(name).cloned()
    }
    fn set(&self, name: &str, value: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(name.into(), value.into());
        Ok(())
    }
    fn delete(&self, name: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(name);
        Ok(())
    }
}
