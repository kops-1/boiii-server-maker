//! Paired BOIII gateway. Keys are separate from settings, presets and diagnostics.
use crate::{fsutil, router::is_internet_address, Error, Result};
use bsm_gateway::Route;
use sha2::{Digest, Sha256};
use std::path::Path;

// Release-reviewed operator certificates only. Never fetch a node list from a user-supplied URL.
const CATALOG: &[u8] = include_bytes!("community-gateways.json");

fn catalog(bytes: &[u8]) -> Result<Vec<Route>> {
    let nodes: Vec<bsm_gateway::CommunityNode> = serde_json::from_slice(bytes)?;
    if nodes.is_empty() {
        return Ok(Vec::new());
    }
    let routes = nodes
        .into_iter()
        .map(|node| node.route().map_err(|e| Error::other(e.to_string())))
        .collect::<Result<Vec<_>>>()?;
    validate(routes)
}

pub fn bundled() -> bool {
    static HAS_NODES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HAS_NODES.get_or_init(|| catalog(CATALOG).is_ok_and(|r| !r.is_empty()))
}

pub fn automatic(s: &crate::settings::Settings, data: &Path) -> bool {
    bundled() && eligible(s, data)
}

fn eligible(s: &crate::settings::Settings, data: &Path) -> bool {
    s.allow_community_gateway
        && !s.use_gateway
        && s.listed
        && !s.port_forwarded
        && s.tunnel_address().is_none()
        && !configured(data)
}

pub(crate) fn community_id() -> String {
    format!("Community gateway {:x}", Sha256::digest(CATALOG))
}

pub fn configured(data: &Path) -> bool {
    data.join("gateway.json").is_file()
}

fn read(file: &Path) -> Result<Vec<u8>> {
    let bad = || {
        Error::other("Cannot read gateway.json. Import a private pairing file from a trusted BSM gateway.")
    };
    if file.metadata().map_err(|_| bad())?.len() > 65536 {
        return Err(bad());
    }
    fsutil::read(file).map_err(|_| bad())
}

fn parse(bytes: &[u8]) -> Result<Vec<Route>> {
    validate(serde_json::from_slice(bytes).map_err(|_| Error::other("Invalid BSM pairing file."))?)
}

fn validate(routes: Vec<Route>) -> Result<Vec<Route>> {
    let bad = || {
        Error::other("Expected one to eight BSM gateways with public IPv4 addresses and separate game and tunnel ports.")
    };
    if !(1..=8).contains(&routes.len())
        || routes.iter().any(|r| {
            !is_internet_address(*r.endpoint.ip())
                || r.endpoint.port() < 1024
                || r.game_port < 1024
                || r.game_port == r.endpoint.port()
        })
    {
        return Err(bad());
    }
    if routes.iter().any(|r| r.verify().is_err()) {
        return Err(Error::other(
            "A gateway certificate in this file is not valid. Ask the operator for a new gateway.json.",
        ));
    }
    Ok(routes)
}

pub fn import(data: &Path, file: &Path) -> Result<usize> {
    let routes = parse(&read(file)?)?;
    std::fs::create_dir_all(data).map_err(|e| Error::other(e.to_string()))?;
    fsutil::write_whole(&data.join("gateway.json"), &serde_json::to_string(&routes)?)?;
    Ok(routes.len())
}

pub(crate) fn identity(data: &Path) -> String {
    let Ok(bytes) = read(&data.join("gateway.json")) else { return "BSM gateway unavailable".into() };
    format!("BSM gateway {:x}", Sha256::digest(bytes))
}

pub(crate) fn routes(data: &Path, expected: &str) -> Result<Vec<Route>> {
    if expected == community_id() && bundled() {
        return catalog(CATALOG);
    }
    let bytes = read(&data.join("gateway.json"))?;
    if format!("BSM gateway {:x}", Sha256::digest(&bytes)) != expected {
        return Err(Error::other("The paired gateway changed. Press Go public again."));
    }
    parse(&bytes)
}

/// Pairing and latency checks never bind the gateway game socket.
pub fn check(data: &Path) -> Result<String> {
    let id = if !configured(data) && bundled() { community_id() } else { identity(data) };
    let routes = routes(data, &id)?;
    let best = bsm_gateway::runtime()
        .and_then(|rt| rt.block_on(bsm_gateway::fastest(routes)))
        .map_err(|e| Error::other(e.to_string()))?;
    Ok(format!(
        "{} · {} ms to the gateway (median of three checks). Player ping depends on their route too.",
        best.route.public(),
        best.latency.as_millis()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_catalog_and_community_policy() {
        let _ = catalog(CATALOG).expect("invalid embedded gateway catalog");
        let d = tempfile::tempdir().unwrap();
        let mut s = crate::settings::Settings::default();
        assert!(eligible(&s, d.path()));
        s.allow_community_gateway = false;
        assert!(!eligible(&s, d.path()));
        s.allow_community_gateway = true;
        s.port_forwarded = true;
        assert!(!eligible(&s, d.path()));
        s.port_forwarded = false;
        s.listed = false;
        assert!(!eligible(&s, d.path()));
        s.listed = true;
        std::fs::write(d.path().join("gateway.json"), b"broken").unwrap();
        assert!(!eligible(&s, d.path()));
        let (server, node) =
            bsm_gateway::Gateway::community("8.8.8.8:41000".parse().unwrap(), 27017).unwrap();
        assert_eq!(catalog(&serde_json::to_vec(&[node]).unwrap()).unwrap().len(), 1);
        assert!(catalog(&serde_json::to_vec(&[server.route]).unwrap()).is_err());
    }

    #[test]
    fn import_rejects_a_corrupt_certificate_without_saving() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pair.json");
        let gw = bsm_gateway::Gateway::generate("8.8.8.8:41000".parse().unwrap(), 27017).unwrap();
        let mut json = serde_json::to_value([gw.route]).unwrap();
        std::fs::write(&file, serde_json::to_vec(&json).unwrap()).unwrap();
        assert_eq!(import(dir.path(), &file).unwrap(), 1);
        std::fs::remove_file(dir.path().join("gateway.json")).unwrap();
        json[0]["certificate"] = serde_json::json!([1, 2, 3]);
        std::fs::write(&file, serde_json::to_vec(&json).unwrap()).unwrap();
        let error = import(dir.path(), &file).unwrap_err().to_string();
        assert!(error.contains("certificate"), "{error}");
        assert!(!configured(dir.path()));
    }

    #[test]
    fn only_explicit_pairings_and_no_private_or_shared_addresses() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pair.json");
        for ip in ["127.0.0.1", "100.64.1.2", "192.168.1.1", "8.8.8.8"] {
            let gw = bsm_gateway::Gateway::generate(format!("{ip}:41000").parse().unwrap(), 27017).unwrap();
            std::fs::write(&file, serde_json::to_vec(&[gw.route]).unwrap()).unwrap();
            assert_eq!(import(dir.path(), &file).is_ok(), ip == "8.8.8.8");
        }
        let id = identity(dir.path());
        assert_eq!(routes(dir.path(), &id).unwrap().len(), 1);
        assert!(routes(dir.path(), "changed").is_err());
    }
}
