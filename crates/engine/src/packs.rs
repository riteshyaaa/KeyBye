use anyhow::{Context, Result, ensure};
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};

pub const REVISION: &str = "0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239";

#[derive(Clone, Copy, Debug)]
pub struct Pack {
    pub file: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    pub name: &'static str,
    pub codes: &'static str,
}

pub fn catalog() -> impl Iterator<Item = Pack> {
    include_str!("../packs.tsv").lines().map(|line| {
        let mut cols = line.split('\t');
        Pack {
            file: cols.next().unwrap(),
            size: cols.next().unwrap().parse().unwrap(),
            sha256: cols.next().unwrap(),
            name: cols.next().unwrap(),
            codes: cols.next().unwrap(),
        }
    })
}

pub fn vad() -> Pack {
    catalog().next().unwrap()
}
pub fn for_language(lang: &str) -> Result<Pack> {
    catalog()
        .skip(1)
        .find(|p| {
            p.codes
                .split(',')
                .any(|code| code.eq_ignore_ascii_case(lang))
        })
        .context("Unknown language. See keybye list for exact codes")
}
impl Pack {
    pub(crate) fn checked(&self, path: &Path) -> Result<Vec<u8>> {
        let file = File::open(path)
            .with_context(|| format!("Missing {}. Run keybye fetch LANGUAGE", self.file))?;
        ensure!(
            file.metadata()?.len() == self.size,
            "Incorrect size for {}",
            self.file
        );
        let mut bytes = Vec::with_capacity(self.size as usize);
        file.take(self.size + 1).read_to_end(&mut bytes)?;
        ensure!(
            format!("{:x}", Sha256::digest(&bytes)) == self.sha256,
            "SHA-256 mismatch for {}",
            self.file
        );
        Ok(bytes)
    }
    pub fn verify(&self, path: &Path) -> Result<()> {
        self.checked(path).map(drop)
    }
    pub(crate) fn decode(&self, root: &Path) -> Result<Vec<u8>> {
        let bytes = self.checked(&root.join(self.file))?;
        let mut raw = Vec::new();
        GzDecoder::new(&bytes[..])
            .take(128 * 1024 * 1024 + 1)
            .read_to_end(&mut raw)?;
        ensure!(raw.len() <= 128 * 1024 * 1024, "Pack too large");
        Ok(raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_consistent() {
        assert_eq!(catalog().count(), 38);
        for p in catalog() {
            assert_eq!(p.sha256.len(), 64);
            assert!(p.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(p.file.ends_with(".gz") && !p.file.contains(['/', '\\']));
        }
        assert_eq!(
            for_language("hi").unwrap().file,
            for_language("mr").unwrap().file
        );
        assert!(for_language("en,hi").is_err());
        assert!(for_language("").is_err());
        assert!(for_language("../en").is_err());
    }
    #[test]
    fn reject_tampering() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("packs.tsv");
        let mut p = vad();
        p.size = path.metadata().unwrap().len();
        assert!(p.verify(&path).unwrap_err().to_string().contains("SHA-256"));
    }
}
