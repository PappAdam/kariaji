fn main() {
    load_dotenv();
    embuild::espidf::sysenv::output();
}

/// Loads compile-time `KEY=VALUE` pairs from `.env` when not already set in the environment.
fn load_dotenv() {
    println!("cargo:rerun-if-changed=.env");

    let Ok(contents) = std::fs::read_to_string(".env") else {
        return;
    };

    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim().trim_matches('"').trim_matches('\'');
        if !key.is_empty() && std::env::var_os(key).is_none() {
            println!("cargo:rustc-env={key}={value}");
        }
    }
}
