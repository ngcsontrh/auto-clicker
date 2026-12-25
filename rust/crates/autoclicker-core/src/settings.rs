use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use thiserror::Error;

use crate::models::AppSettings;

#[derive(Debug, Error)]
pub enum SettingsError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Invalid settings values")]
    InvalidSettings,
    #[error("Settings file path has no parent directory")]
    MissingParentDirectory,
}

pub struct SettingsService {
    path: PathBuf,
    current: AppSettings,
}

impl SettingsService {
    pub fn with_default_path() -> Self {
        Self::new(default_settings_path())
    }

    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            current: AppSettings::default(),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn current(&self) -> &AppSettings {
        &self.current
    }

    pub fn load(&mut self) -> Result<&AppSettings, SettingsError> {
        if !self.path.exists() {
            self.current = AppSettings::default();
            return Ok(&self.current);
        }

        let content = fs::read_to_string(&self.path)?;
        let parsed: AppSettings = serde_json::from_str(&content)?;
        if !parsed.is_valid() {
            return Err(SettingsError::InvalidSettings);
        }

        self.current = parsed;
        Ok(&self.current)
    }

    pub fn save(&mut self, settings: AppSettings) -> Result<(), SettingsError> {
        if !settings.is_valid() {
            return Err(SettingsError::InvalidSettings);
        }

        let parent = self
            .path
            .parent()
            .ok_or(SettingsError::MissingParentDirectory)?;
        fs::create_dir_all(parent)?;

        let json = serde_json::to_string_pretty(&settings)?;
        fs::write(&self.path, json)?;
        self.current = settings;
        Ok(())
    }
}

pub fn default_settings_path() -> PathBuf {
    if let Some(proj) = ProjectDirs::from("com", "ngcsontrh", "AutoClicker") {
        proj.config_dir().join("Settings.json")
    } else {
        PathBuf::from("Settings.json")
    }
}
