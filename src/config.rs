use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::errors::QiitaError;

pub const PACKAGE_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const USER_AGENT_NAME: &str = "QiitaCLI";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UserConfig {
    #[serde(default)]
    pub include_private: bool,
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
}

fn default_host() -> String {
    "localhost".to_string()
}

fn default_port() -> u16 {
    8888
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            include_private: false,
            host: default_host(),
            port: default_port(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Credential {
    pub access_token: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CredentialFile {
    pub default: String,
    pub credentials: Vec<Credential>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigOptions {
    pub credential_dir: Option<String>,
    pub profile: Option<String>,
    pub items_root_dir: Option<String>,
    pub user_config_dir: Option<String>,
    pub verbose: bool,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub credential_dir: PathBuf,
    pub profile: Option<String>,
    pub items_root_dir: PathBuf,
    pub user_config_dir: PathBuf,
    pub verbose: bool,
}

impl Config {
    pub fn load(opts: ConfigOptions) -> Result<Self, QiitaError> {
        let cwd = env::current_dir()?;
        let credential_dir = resolve_credential_dir(&cwd, opts.credential_dir.as_deref());
        let items_root_dir = resolve_items_root_dir(&cwd, opts.items_root_dir.as_deref());
        let user_config_dir = resolve_user_config_dir(&cwd, opts.user_config_dir.as_deref());

        Ok(Self {
            credential_dir,
            profile: opts.profile,
            items_root_dir,
            user_config_dir,
            verbose: opts.verbose,
        })
    }

    pub fn user_config_path(&self) -> PathBuf {
        self.user_config_dir.join("qiita.config.json")
    }

    pub fn credential_file_path(&self) -> PathBuf {
        self.credential_dir.join("credentials.json")
    }

    pub fn get_user_config(&self) -> Result<UserConfig, QiitaError> {
        let path = self.user_config_path();
        if !path.exists() {
            return Ok(UserConfig::default());
        }
        let raw = fs::read_to_string(&path)?;
        let parsed: UserConfig = serde_json::from_str(&raw)?;
        Ok(parsed)
    }

    pub fn get_credential(&self) -> Result<Credential, QiitaError> {
        let data = self.load_credential_file()?;
        let target_profile = self.profile.as_deref().unwrap_or(&data.default);
        data.credentials
            .into_iter()
            .find(|c| c.name == target_profile)
            .ok_or_else(|| QiitaError::CredentialProfileNotFound(target_profile.to_string()))
    }

    pub fn load_credential_file(&self) -> Result<CredentialFile, QiitaError> {
        if let Ok(token) = env::var("QIITA_TOKEN")
            && !token.is_empty()
        {
            return Ok(CredentialFile {
                default: "environment variable".to_string(),
                credentials: vec![Credential {
                    access_token: token,
                    name: "environment variable".to_string(),
                }],
            });
        }

        let path = self.credential_file_path();
        if !path.exists() {
            return Err(QiitaError::Unauthorized(format!(
                "Credential file not found: {}",
                path.display()
            )));
        }
        let raw = fs::read_to_string(&path)?;
        let parsed: CredentialFile = serde_json::from_str(&raw)?;
        Ok(parsed)
    }

    pub fn set_credential(&self, credential: Credential) -> Result<(), QiitaError> {
        let path = self.credential_file_path();
        let mut data = if path.exists() {
            let raw = fs::read_to_string(&path)?;
            serde_json::from_str::<CredentialFile>(&raw)?
        } else {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            CredentialFile {
                default: credential.name.clone(),
                credentials: Vec::new(),
            }
        };

        data.credentials.retain(|c| c.name != credential.name);
        data.credentials.push(credential);

        let serialized = serde_json::to_string_pretty(&data)?;
        fs::write(&path, serialized)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let perms = fs::Permissions::from_mode(0o600);
            let _ = fs::set_permissions(&path, perms);
        }
        Ok(())
    }

    pub fn qiita_domain() -> String {
        env::var("QIITA_DOMAIN")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "qiita.com".to_string())
    }
}

fn resolve_path(cwd: &Path, maybe_rel: &str) -> PathBuf {
    let p = PathBuf::from(maybe_rel);
    if p.is_absolute() { p } else { cwd.join(p) }
}

fn resolve_credential_dir(cwd: &Path, cli_opt: Option<&str>) -> PathBuf {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("qiita-cli");
    }
    if let Some(dir) = cli_opt {
        return resolve_path(cwd, dir);
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config")
        .join("qiita-cli")
}

fn resolve_items_root_dir(cwd: &Path, cli_opt: Option<&str>) -> PathBuf {
    if let Ok(env_root) = env::var("QIITA_CLI_ITEMS_ROOT")
        && !env_root.is_empty()
    {
        return PathBuf::from(env_root);
    }
    if let Some(dir) = cli_opt {
        return resolve_path(cwd, dir);
    }
    cwd.to_path_buf()
}

fn resolve_user_config_dir(cwd: &Path, cli_opt: Option<&str>) -> PathBuf {
    if let Ok(env_dir) = env::var("QIITA_CLI_USER_CONFIG_DIR")
        && !env_dir.is_empty()
    {
        return PathBuf::from(env_dir);
    }
    if let Some(dir) = cli_opt {
        return resolve_path(cwd, dir);
    }
    cwd.to_path_buf()
}
