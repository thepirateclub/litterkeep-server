//! Загрузка TLS-материала: DER-файлы первой версии и PEM-цепочка с ключом.
//!
//! PEM-разбор собственный и без внешних зависимостей: сертификаты и ключ
//! проверяются `rustls` до открытия listener-а, поэтому ошибочный материал
//! никогда не превращается в молчаливо принятую конфигурацию.
use rustls::{
    ServerConfig,
    pki_types::{
        CertificateDer, PrivateKeyDer, PrivatePkcs1KeyDer, PrivatePkcs8KeyDer, PrivateSec1KeyDer,
    },
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock, PoisonError, RwLock},
};

/// Поддерживаемые представления закрытого ключа.
enum KeyMaterial {
    Pkcs8(Vec<u8>),
    Pkcs1(Vec<u8>),
    Sec1(Vec<u8>),
}

/// Цепочка сертификатов и закрытый ключ одного listener-а.
pub struct ServerMaterial {
    certificates: Vec<Vec<u8>>,
    key: KeyMaterial,
}

impl ServerMaterial {
    /// Читает материал, определяя PEM или DER, и запоминает пути для ротации.
    ///
    /// Регистрация путей здесь, а не в каждой CLI-команде: забытый вызов
    /// молча отключил бы горячую перезагрузку на одном из режимов запуска.
    pub fn load(certificate: impl AsRef<Path>, private_key: impl AsRef<Path>) -> io::Result<Self> {
        let material = Self::load_any(certificate.as_ref(), private_key.as_ref())?;
        install_paths(certificate, private_key);
        Ok(material)
    }

    /// Читает PEM-цепочку сертификатов и PEM-ключ, не сохраняя дескрипторы.
    pub fn load_pem(
        certificate: impl AsRef<Path>,
        private_key: impl AsRef<Path>,
    ) -> io::Result<Self> {
        Self::from_pem(
            &fs::read_to_string(certificate)?,
            &fs::read_to_string(private_key)?,
        )
    }

    /// Читает материал, определяя PEM или DER по началу файла сертификата.
    pub fn load_any(
        certificate: impl AsRef<Path>,
        private_key: impl AsRef<Path>,
    ) -> io::Result<Self> {
        let certificate_bytes = fs::read(certificate)?;
        let key_bytes = fs::read(private_key)?;
        if !certificate_bytes.starts_with(b"-----BEGIN") {
            return Ok(Self {
                certificates: vec![certificate_bytes],
                key: KeyMaterial::Pkcs8(key_bytes),
            });
        }
        let certificate_text = String::from_utf8(certificate_bytes)
            .map_err(|_| invalid("pem certificate file is not utf8"))?;
        let key_text =
            String::from_utf8(key_bytes).map_err(|_| invalid("pem key file is not utf8"))?;
        Self::from_pem(&certificate_text, &key_text)
    }

    /// Разбирает PEM-текст цепочки и ключа.
    pub fn from_pem(certificate_text: &str, key_text: &str) -> io::Result<Self> {
        let certificates: Vec<Vec<u8>> = crate::pem::blocks(certificate_text)?
            .into_iter()
            .filter(|(label, _)| label == "CERTIFICATE")
            .map(|(_, der)| der)
            .collect();
        if certificates.is_empty() {
            return Err(invalid("pem certificate file has no certificate"));
        }
        let (label, der) = crate::pem::blocks(key_text)?
            .into_iter()
            .find(|(label, _)| label.ends_with("PRIVATE KEY"))
            .ok_or_else(|| invalid("pem key file has no private key"))?;
        let key = match label.as_str() {
            "PRIVATE KEY" => KeyMaterial::Pkcs8(der),
            "RSA PRIVATE KEY" => KeyMaterial::Pkcs1(der),
            "EC PRIVATE KEY" => KeyMaterial::Sec1(der),
            _ => return Err(invalid("unsupported pem private key label")),
        };
        Ok(Self { certificates, key })
    }

    /// Число сертификатов в цепочке до сборки конфигурации.
    pub fn chain_len(&self) -> usize {
        self.certificates.len()
    }

    /// Собирает конфигурацию rustls и тем самым проверяет пару ключ-сертификат.
    pub fn server_config(self) -> Result<Arc<ServerConfig>, rustls::Error> {
        let chain: Vec<CertificateDer<'static>> = self
            .certificates
            .into_iter()
            .map(CertificateDer::from)
            .collect();
        let key = match self.key {
            KeyMaterial::Pkcs8(der) => PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(der)),
            KeyMaterial::Pkcs1(der) => PrivateKeyDer::Pkcs1(PrivatePkcs1KeyDer::from(der)),
            KeyMaterial::Sec1(der) => PrivateKeyDer::Sec1(PrivateSec1KeyDer::from(der)),
        };
        let config = ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(chain, key)?;
        Ok(Arc::new(config))
    }
}

/// Разбирает файл доверенных CA: PEM с блоками CERTIFICATE или один DER.
///
/// Возвращает DER-сертификаты в порядке файла. Пустой файл, PEM-блок с чужой
/// меткой, незакрытый блок и повреждённый base64 отклоняются; содержимое DER
/// проверяется при сборке корневого хранилища.
pub fn ca_certificates(bytes: &[u8]) -> io::Result<Vec<Vec<u8>>> {
    if bytes.is_empty() {
        return Err(invalid("ca file is empty"));
    }
    if !bytes.starts_with(b"-----BEGIN") {
        return Ok(vec![bytes.to_vec()]);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| invalid("pem ca file is not utf8"))?;
    let mut certificates = Vec::new();
    for (label, der) in crate::pem::blocks(text)? {
        if label != "CERTIFICATE" {
            return Err(invalid("pem ca file contains a non-certificate block"));
        }
        certificates.push(der);
    }
    Ok(certificates)
}

fn paths_slot() -> &'static RwLock<Option<(PathBuf, PathBuf)>> {
    static PATHS: OnceLock<RwLock<Option<(PathBuf, PathBuf)>>> = OnceLock::new();
    PATHS.get_or_init(|| RwLock::new(None))
}

/// Запоминает пути материала для горячей ротации без перезапуска процесса.
pub fn install_paths(certificate: impl AsRef<Path>, private_key: impl AsRef<Path>) {
    let value = (
        certificate.as_ref().to_path_buf(),
        private_key.as_ref().to_path_buf(),
    );
    *paths_slot().write().unwrap_or_else(PoisonError::into_inner) = Some(value);
}

/// Возвращает установленные пути ротации.
pub fn reload_paths() -> Option<(PathBuf, PathBuf)> {
    paths_slot()
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Перечитывает материал по установленным путям и собирает новую конфигурацию.
pub fn reload() -> io::Result<Arc<ServerConfig>> {
    let (certificate, key) = reload_paths().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "tls material paths are not configured",
        )
    })?;
    ServerMaterial::load_any(certificate, key)?
        .server_config()
        .map_err(io::Error::other)
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Отсутствующий секрет не маскируется пустой конфигурацией TLS.
    #[test]
    fn missing_material_is_an_io_error() {
        let absent = std::env::temp_dir().join("litterkeep-tls-material-absent");
        assert!(ServerMaterial::load(&absent, &absent).is_err());
        assert!(ServerMaterial::load_pem(&absent, &absent).is_err());
    }

    /// Пустые DER-файлы не становятся работоспособной TLS-конфигурацией.
    #[test]
    fn invalid_der_is_rejected_by_rustls() {
        let material = ServerMaterial {
            certificates: vec![Vec::new()],
            key: KeyMaterial::Pkcs8(Vec::new()),
        };
        assert!(material.server_config().is_err());
    }

    /// PEM-пара из самоподписанного сертификата и PKCS#8 ключа собирается.
    #[test]
    fn pem_pair_builds_a_server_config() {
        let (certificate, key) = self_signed();
        let material = ServerMaterial::from_pem(&certificate, &key).expect("pem material");
        assert_eq!(material.chain_len(), 1);
        assert!(material.server_config().is_ok());
    }

    /// Цепочка сохраняет порядок всех сертификатов файла.
    #[test]
    fn pem_chain_keeps_every_certificate_in_order() {
        let (first, key) = self_signed();
        let (second, _) = self_signed();
        let chain = format!("{first}{second}");
        let material = ServerMaterial::from_pem(&chain, &key).expect("pem chain");
        assert_eq!(material.chain_len(), 2);
    }

    /// Чужой материал не превращается в принятую конфигурацию.
    #[test]
    fn pem_without_certificate_or_with_foreign_key_is_rejected() {
        let (certificate, key) = self_signed();
        assert!(ServerMaterial::from_pem(&key, &key).is_err());
        assert!(ServerMaterial::from_pem(&certificate, &certificate).is_err());
        assert!(ServerMaterial::from_pem(&certificate, "not a pem file").is_err());
        let encrypted =
            "-----BEGIN ENCRYPTED PRIVATE KEY-----\nYQ==\n-----END ENCRYPTED PRIVATE KEY-----\n";
        assert!(ServerMaterial::from_pem(&certificate, encrypted).is_err());
    }

    /// Ротация перечитывает файлы и собирает новую конфигурацию без рестарта.
    #[test]
    fn reload_reads_the_installed_material_again() {
        let (certificate, key) = self_signed();
        let directory =
            std::env::temp_dir().join(format!("litterkeep-tls-reload-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("directory");
        let certificate_path = directory.join("cert.pem");
        let key_path = directory.join("key.pem");
        std::fs::write(&certificate_path, &certificate).expect("certificate");
        std::fs::write(&key_path, &key).expect("key");
        install_paths(&certificate_path, &key_path);
        let first = reload().expect("first reload");
        let (rotated, rotated_key) = self_signed();
        std::fs::write(&certificate_path, &rotated).expect("rotated certificate");
        std::fs::write(&key_path, &rotated_key).expect("rotated key");
        let second = reload().expect("second reload");
        assert!(!Arc::ptr_eq(&first, &second));
        let material = ServerMaterial::load_any(&certificate_path, &key_path).expect("material");
        assert_eq!(material.chain_len(), 1);
        std::fs::remove_dir_all(&directory).expect("cleanup");
    }

    /// Готовит PEM-пару самоподписанного сертификата и его ключа.
    fn self_signed() -> (String, String) {
        let certified = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()])
            .expect("self-signed certificate");
        (certified.cert.pem(), certified.signing_key.serialize_pem())
    }
}
