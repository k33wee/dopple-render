use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ServerSecurityMode {
    #[default]
    InsecureHttp,
    SecureLanTls,
}

impl ServerSecurityMode {
    pub fn scheme(self) -> &'static str {
        match self {
            ServerSecurityMode::InsecureHttp => "http",
            ServerSecurityMode::SecureLanTls => "https",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ServerSecurityMode::InsecureHttp => "HTTP (insecure)",
            ServerSecurityMode::SecureLanTls => "HTTPS",
        }
    }
}

#[derive(Debug, Clone)]
pub struct TlsStatus {
    pub cert_path: PathBuf,
    pub key_path: PathBuf,
    pub reused_existing: bool,
}

pub fn ensure_lan_tls_certificate() -> Result<TlsStatus, String> {
    let data_dir = resolve_data_dir()?;
    fs::create_dir_all(&data_dir)
        .map_err(|e| format!("Failed to create data dir {}: {}", data_dir.display(), e))?;

    let cert_path = data_dir.join("lan-cert.pem");
    let key_path = data_dir.join("lan-key.pem");

    let cert_exists = cert_path.exists();
    let key_exists = key_path.exists();

    if cert_exists && key_exists {
        return Ok(TlsStatus {
            cert_path,
            key_path,
            reused_existing: true,
        });
    }

    let mut params = rcgen::CertificateParams::new(vec!["localhost".to_string()])
        .map_err(|e| format!("Failed to create certificate params: {}", e))?;

    if let Some(ip) = local_ipaddress::get()
        && let Ok(parsed_ip) = ip.parse::<std::net::IpAddr>()
    {
        params
            .subject_alt_names
            .push(rcgen::SanType::IpAddress(parsed_ip));
    }

    let key_pair =
        rcgen::KeyPair::generate().map_err(|e| format!("Failed to generate TLS keypair: {}", e))?;
    let cert = params
        .self_signed(&key_pair)
        .map_err(|e| format!("Failed to generate self-signed certificate: {}", e))?;

    fs::write(&cert_path, cert.pem()).map_err(|e| {
        format!(
            "Failed to write TLS certificate {}: {}",
            cert_path.display(),
            e
        )
    })?;
    fs::write(&key_path, key_pair.serialize_pem())
        .map_err(|e| format!("Failed to write TLS key {}: {}", key_path.display(), e))?;

    Ok(TlsStatus {
        cert_path,
        key_path,
        reused_existing: false,
    })
}

fn resolve_data_dir() -> Result<PathBuf, String> {
    resolve_data_dir_from(std::env::var_os("XDG_DATA_HOME"), std::env::var_os("HOME"))
}

fn resolve_data_dir_from(
    xdg_data_home: Option<OsString>,
    home: Option<OsString>,
) -> Result<PathBuf, String> {
    if let Some(xdg_data_home) = xdg_data_home {
        return Ok(Path::new(&xdg_data_home).join("dopple-render"));
    }

    let home = home.ok_or("HOME is not set".to_string())?;
    Ok(Path::new(&home).join(".local/share/dopple-render"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn security_mode_scheme_and_label_are_stable() {
        assert_eq!(
            ServerSecurityMode::default(),
            ServerSecurityMode::InsecureHttp
        );
        assert_eq!(ServerSecurityMode::InsecureHttp.scheme(), "http");
        assert_eq!(ServerSecurityMode::SecureLanTls.scheme(), "https");
        assert_eq!(ServerSecurityMode::InsecureHttp.label(), "HTTP (insecure)");
        assert_eq!(ServerSecurityMode::SecureLanTls.label(), "HTTPS");
    }

    #[test]
    fn resolve_data_dir_prefers_xdg_data_home() {
        let xdg = std::env::temp_dir()
            .join("dopple-render-test-xdg-data-home")
            .into_os_string();
        let home = std::env::temp_dir()
            .join("dopple-render-test-home")
            .into_os_string();
        let resolved =
            resolve_data_dir_from(Some(xdg.clone()), Some(home)).expect("resolve data dir");
        assert_eq!(resolved, Path::new(&xdg).join("dopple-render"));
    }

    #[test]
    fn resolve_data_dir_falls_back_to_home() {
        let home = std::env::temp_dir()
            .join("dopple-render-test-home-fallback")
            .into_os_string();
        let resolved = resolve_data_dir_from(None, Some(home.clone())).expect("resolve data dir");
        assert_eq!(
            resolved,
            Path::new(&home).join(".local/share/dopple-render")
        );
    }

    #[test]
    fn resolve_data_dir_errors_without_home_and_xdg() {
        let err = resolve_data_dir_from(None, None).expect_err("expected missing HOME error");
        assert!(err.contains("HOME is not set"));
    }
}
