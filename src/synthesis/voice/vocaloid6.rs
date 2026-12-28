//! VOCALOID6 voice package support: detection of `v6.yaml` + `bank.json`
//! packages and a safe wrapper over the vendored Freeloid OpenV6 engine
//! (`native/freeloid`). Voicebanks are never bundled.
use std::path::{Path, PathBuf};
use freeloid_engine_v6::VoiceBank;
use super::{
    Result, VoiceArtwork, VoiceAvailability, VoiceCatalogEntry, VoiceConfiguration,
    VoiceError, VoiceFamily, VoiceRevision,
};

const CONFIG_FILE: &str = "v6.yaml";
const REGISTRATION_FILE: &str = "bank.json";

#[derive(Clone, Debug)]
pub(crate) struct V6Voice {
    /// Identity path on disk (the real package directory).
    pub directory: PathBuf,
    pub database_id: String,
    pub language_id: i32,
    pub bank: VoiceBank,
    pub configuration: VoiceConfiguration,
}

/// True when the directory directly holds a V6 package configuration.
pub(crate) fn is_bank(path: &Path) -> bool {
    path.is_dir() && path.join(CONFIG_FILE).is_file() && path.join(REGISTRATION_FILE).is_file()
}

fn describe(bank: VoiceBank) -> Option<V6Voice> {
    if !is_bank(&bank.root) {
        return None;
    }
    let language_id = bank.language_id()?;
    let name = if bank.name.is_empty() {
        bank.root.file_name().map_or_else(|| "VOCALOID6".to_owned(), |name| name.to_string_lossy().into_owned())
    } else { bank.name.clone() };
    // RynthVX spells the V6 Chinese language "mandarin"; the package label is "chinese".
    let language = match language_id {
        0 => "japanese",
        1 => "english",
        4 => "mandarin",
        _ => bank.language.as_str(),
    };
    let configuration = VoiceConfiguration::vocaloid6(
        name.clone(),
        "6.0.0".into(),
        "VOCALOID6".into(),
        language.into(),
    );
    Some(V6Voice { directory: bank.root.clone(), database_id: format!("v6:{name}"), language_id, bank, configuration })
}

/// The V6 package a path selects.
pub(crate) fn native_voice(path: &Path) -> Result<Option<V6Voice>> {
    if !is_bank(path) {
        return Ok(None);
    }
    let bank = path.canonicalize()?;
    let package = VoiceBank::from_voice_path(bank.clone()).ok_or_else(|| {
        VoiceError::new("VOCALOID6 voice package is missing model files or has an invalid v6.yaml / bank.json")
    })?;
    Ok(describe(package))
}

/// True when `path` names a renderable V6 package.
pub(crate) fn available(path: &Path) -> bool {
    is_bank(path) && VoiceBank::from_voice_path(path.to_path_buf()).is_some()
}

/// Catalog entries for a package directory: one entry per package.
pub(crate) fn native_entries(path: &Path) -> Result<Option<(Vec<VoiceCatalogEntry>, Vec<String>)>> {
    Ok(native_voice(path)?.map(|voice| (vec![voice.catalog_entry()], Vec::new())))
}

impl V6Voice {
    pub fn load(path: &Path) -> Result<Self> {
        native_voice(path)?.ok_or_else(|| {
            VoiceError::new("Select a VOCALOID6 voice package directory containing v6.yaml and bank.json")
        })
    }
    pub fn catalog_entry(&self) -> VoiceCatalogEntry {
        let artwork = |path: &Option<PathBuf>| path.as_ref().and_then(|path| VoiceArtwork::from_file(path.clone()).ok());
        VoiceCatalogEntry {
            database_id: self.database_id.clone(),
            revision: VoiceRevision::release(6),
            model_version: Some(self.configuration.model_version),
            family: Some(VoiceFamily::Vocaloid6),
            directory: self.directory.clone(),
            display_name: self.configuration.name.clone(),
            vendor: self.configuration.vendor.clone(),
            localized_names: Default::default(),
            localized_vendors: Default::default(),
            genres: Vec::new(),
            gender: None,
            pitch_range: None,
            languages: self.configuration.supported_languages.clone(),
            icon: artwork(&self.bank.profile),
            portrait: artwork(&self.bank.portrait),
            availability: VoiceAvailability::Loadable,
            configuration: Some(self.configuration.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn png_header(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        bytes
    }

    fn package(label: &str) -> PathBuf {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("rynthvx-v6-test-{label}-{}-{unique}", std::process::id()));
        let bank = root.join("Test Voice V6");
        fs::create_dir_all(&bank).unwrap();
        fs::write(bank.join("v6.yaml"), "format_version: 1\nbank_id: TESTBANK\nlanguage_id: 0\n").unwrap();
        fs::write(bank.join("bank.json"), r#"{"Components\\TESTBANK":{"PModelName":"test","TModelName":"test","NPIdx":0}}"#).unwrap();
        fs::write(bank.join("character.txt"), "name=Test Voice (V6)\n").unwrap();
        fs::write(bank.join("test.vtb2"), b"timbre").unwrap();
        fs::write(bank.join("test.vpit"), b"pitch").unwrap();
        fs::write(bank.join("test.vtmg"), b"timing").unwrap();
        root
    }

    #[test]
    fn package_becomes_a_catalog_entry_with_artwork() {
        let root = package("entry");
        let bank = root.join("Test Voice V6");
        fs::write(bank.join("icon.png"), png_header(60, 60)).unwrap();
        fs::write(bank.join("standing.png"), png_header(256, 512)).unwrap();
        let catalog = super::super::VoiceCatalog::scan(&root).unwrap();
        assert_eq!(catalog.entries.len(), 1);
        let entry = &catalog.entries[0];
        assert_eq!(entry.database_id, "v6:Test Voice (V6)");
        assert_eq!(entry.display_name, "Test Voice (V6)");
        assert_eq!(entry.family, Some(VoiceFamily::Vocaloid6));
        assert_eq!(entry.revision, VoiceRevision::release(6));
        assert_eq!(entry.directory, bank.canonicalize().unwrap());
        assert_eq!(entry.languages, ["japanese"]);
        assert!(entry.availability.is_loadable());
        assert!(entry.configuration.as_ref().is_some_and(|config| config.family == VoiceFamily::Vocaloid6));
        let icon = entry.icon.clone().expect("icon.png becomes the catalog icon");
        let portrait = entry.portrait.clone().expect("standing.png becomes the catalog portrait");
        assert!(matches!(icon, VoiceArtwork::File { ref path, .. } if path == &bank.canonicalize().unwrap().join("icon.png")));
        assert!(matches!(portrait, VoiceArtwork::File { ref path, .. } if path == &bank.canonicalize().unwrap().join("standing.png")));
        assert!(available(&bank));
        let voice = native_voice(&bank).unwrap().unwrap();
        assert_eq!(voice.language_id, 0);
        assert!(matches!(VoiceBank::from_voice_path(bank.clone()), Some(bank) if bank.model_paths().is_some()));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn package_without_models_is_rejected_but_not_mistaken_for_a_bank() {
        let root = package("models");
        let bank = root.join("Test Voice V6");
        fs::remove_file(bank.join("test.vtb2")).unwrap();
        assert!(is_bank(&bank));
        assert!(!available(&bank));
        assert!(native_voice(&bank).is_err());
        assert!(native_voice(&root).unwrap().is_none());
        // Scanning the broken package directly reports the problem instead of hiding it.
        assert!(super::super::VoiceCatalog::scan(&bank).is_err());
        fs::remove_file(bank.join("bank.json")).unwrap();
        assert!(!is_bank(&bank));
        assert!(native_voice(&bank).unwrap().is_none());
        let _ = fs::remove_dir_all(&root);
    }
}
