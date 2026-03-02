use assert_cmd::Command;
use std::fs;
use std::path::PathBuf;
use tempfile::{tempdir, TempDir};

pub struct TestEnv {
    _temp: TempDir,
    config_home: PathBuf,
    cache_home: PathBuf,
    data_home: PathBuf,
    home: PathBuf,
}

impl TestEnv {
    pub fn new() -> Self {
        let temp = tempdir().unwrap();
        let base = temp.path().to_path_buf();
        let config_home = base.join("config");
        let cache_home = base.join("cache");
        let data_home = base.join("data");

        fs::create_dir_all(&config_home).unwrap();
        fs::create_dir_all(&cache_home).unwrap();
        fs::create_dir_all(&data_home).unwrap();

        Self {
            _temp: temp,
            config_home,
            cache_home,
            data_home,
            home: base,
        }
    }

    pub fn cmd(&self) -> Command {
        let mut cmd = assert_cmd::cargo::cargo_bin_cmd!("ii");
        cmd.env("XDG_CONFIG_HOME", &self.config_home)
            .env("XDG_CACHE_HOME", &self.cache_home)
            .env("XDG_DATA_HOME", &self.data_home)
            .env("HOME", &self.home);
        cmd
    }

    pub fn repo_file(&self, name: &str) -> PathBuf {
        self.config_home
            .join("ii")
            .join("repos.d")
            .join(format!("{}.conf", name))
    }

    pub fn repo_contents(&self, name: &str) -> String {
        fs::read_to_string(self.repo_file(name)).unwrap()
    }
}
