pub struct Config { pub title: String, pub port: u16, }

pub fn load() -> Config {
    Config { title: "alpha".to_string(), port: 8080, }
}

pub fn rename(cfg: &Config) {
    cfg.new_title();
    let label = cfg.name.clone();
}
