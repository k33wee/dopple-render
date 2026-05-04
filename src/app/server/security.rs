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
            ServerSecurityMode::InsecureHttp => "Standard LAN (HTTP)",
            ServerSecurityMode::SecureLanTls => "Secure LAN (HTTPS)",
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

    let key_pair = rcgen::KeyPair::generate()
        .map_err(|e| format!("Failed to generate TLS keypair: {}", e))?;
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
    fs::write(&key_path, key_pair.serialize_pem()).map_err(|e| {
        format!(
            "Failed to write TLS key {}: {}",
            key_path.display(),
            e
        )
    })?;

    Ok(TlsStatus {
        cert_path,
        key_path,
        reused_existing: false,
    })
}

fn resolve_data_dir() -> Result<PathBuf, String> {
    if let Some(xdg_data_home) = std::env::var_os("XDG_DATA_HOME") {
        return Ok(Path::new(&xdg_data_home).join("dopple-render"));
    }

    let home = std::env::var_os("HOME").ok_or("HOME is not set".to_string())?;
    Ok(Path::new(&home).join(".local/share/dopple-render"))
}
