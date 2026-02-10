#[cfg(test)]
mod tests {
    use toml::Value;

    #[test]
    fn test_parse_toml() {
        let content = r#"enabled = true
name = "antigravity"
url = "https://us-central1-apt.pkg.dev/projects/antigravity-auto-updater-dev"

[deb]
component = "main"
dist = "antigravity-debian"
key_url = "https://us-central1-apt.pkg.dev/doc/repo-signing-key.gpg"
type = "deb"
"#;

        println!("Content:\n{}", content);
        println!("\nAttempting to parse with toml::from_str...");
        match toml::from_str::<toml::value::Table>(content) {
            Ok(table) => {
                println!("Parsed successfully with from_str!");
                println!("Table: {:?}", table);
            }
            Err(e) => {
                println!("Parse error with from_str: {}", e);
            }
        }

        println!("\nAttempting to parse with parse::<Value>()...");
        match content.parse::<Value>() {
            Ok(value) => {
                println!("Parsed successfully with parse!");
                println!("Value: {:?}", value);
            }
            Err(e) => {
                println!("Parse error with parse: {}", e);
                panic!("Failed to parse TOML");
            }
        }
    }
}
