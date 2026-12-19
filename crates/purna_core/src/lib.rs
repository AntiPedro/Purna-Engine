//! Purna Engine core: the Instance tree (Roblox-style DataModel).

/// Names of the top-level services shown in the Explorer.
pub const SERVICES: &[&str] = &[
    "Workspace",
    "Players",
    "Lighting",
    "ReplicatedFirst",
    "ReplicatedStorage",
    "ServerScriptService",
    "ServerStorage",
    "StarterGui",
    "StarterPack",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_service_comes_first() {
        assert_eq!(SERVICES.first(), Some(&"Workspace"));
    }
}
