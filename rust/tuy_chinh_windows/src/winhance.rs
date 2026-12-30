//! Standalone upstream installer. Never run it from the elevated module.
use std::path::{Path, PathBuf};

pub const VERSION: &str = "26.12.20";
const SHA256: &str = "1007332698ca26afb558cf424a7c9fdb1a63acab7b75803a96ff315789d4c2e6";
const SIZE: u64 = 68_396_152;

fn verify(file: &Path) -> Result<(), String> {
    let metadata = file.symlink_metadata().map_err(|e| e.to_string())?;
    if metadata.is_file() && metadata.len() == SIZE &&
        qsu_common::sha256::hash_file(file, None).map_err(|e| e.to_string())?.eq_ignore_ascii_case(SHA256) {
        Ok(())
    } else {
        Err("Bộ cài không khớp SHA-256 hoặc dung lượng công bố. Không sử dụng tệp này.".into())
    }
}

pub fn download(dir: &Path, mut progress: impl FnMut(u64)) -> Result<PathBuf, String> {
    let dest = dir.join(format!("Winhance-{VERSION}.Installer.exe"));
    if dest.exists() {
        verify(&dest).map_err(|e| format!("{e}\n{}", dest.display()))?;
        return Ok(dest);
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let temp = dest.with_extension(format!("{}.part", std::process::id()));
    std::fs::File::create_new(&temp).map_err(|e| e.to_string())?;
    let url = format!("https://github.com/memstechtips/Winhance/releases/download/v{VERSION}/Winhance.Installer.exe");
    let result = (|| {
        let mut previous = 0;
        qsu_common::http::download_file(&url, &temp, |bytes, _| {
            let pct = bytes.saturating_mul(100) / SIZE;
            if pct > previous { previous = pct; progress(pct.min(100)); }
        })?;
        verify(&temp)?;
        std::fs::rename(&temp, &dest).map_err(|e| e.to_string())?;
        Ok(dest)
    })();
    if result.is_err() { let _ = std::fs::remove_file(temp); }
    result
}

#[test]
fn reject_non_installer() {
    assert!(verify(&std::env::current_exe().unwrap()).is_err());
}

#[test]
#[ignore = "Explicit live GitHub download, never runs installer"]
fn upstream_download() {
    let dir = std::env::current_dir().unwrap().join("../target/verified-winhance");
    let path = download(&dir, |_| {}).unwrap();
    assert_eq!(download(&dir, |_| panic!("cache miss")).unwrap(), path);
}
