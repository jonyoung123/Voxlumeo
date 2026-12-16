use serde::Serialize;

/// Response of `get_app_info`. Mirrored by `src/core/tauri/appInfo.ts`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    /// Bumped on any breaking change to this contract.
    pub contract_version: u32,
    pub name: String,
    pub version: String,
    pub tauri_version: String,
    pub os: String,
    pub arch: String,
    pub debug: bool,
}

impl AppInfo {
    pub const CONTRACT_VERSION: u32 = 1;

    pub fn current(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            contract_version: Self::CONTRACT_VERSION,
            name: name.into(),
            version: version.into(),
            tauri_version: tauri::VERSION.to_owned(),
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            debug: cfg!(debug_assertions),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialises_with_camel_case_contract_fields() {
        let json = serde_json::to_value(AppInfo::current("Voxlumeo", "0.1.0")).unwrap();
        for key in [
            "contractVersion",
            "name",
            "version",
            "tauriVersion",
            "os",
            "arch",
            "debug",
        ] {
            assert!(json.get(key).is_some(), "missing {key}");
        }
        assert_eq!(json["contractVersion"], 1);
        assert_eq!(json["name"], "Voxlumeo");
    }
}
