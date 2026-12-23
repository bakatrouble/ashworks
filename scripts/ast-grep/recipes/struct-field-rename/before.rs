pub struct Config {
    pub name: String,
    pub port: u16,
}

pub fn load() -> Config {
    Config {
        name: "alpha".to_string(),
        port: 8080,
    }
}

pub fn rename(cfg: &Config) {
    cfg.old_title();
    let label = cfg.name.clone();
}
