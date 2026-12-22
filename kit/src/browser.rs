//! Open a web page in the user's default browser.

/// Open `url` in the default browser. Only `http://` and `https://` addresses
/// are opened, so a stray value can never start a local program.
pub fn open(url: &str) -> std::io::Result<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a web address: {url}"),
        ));
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map(|_| ())
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map(|_| ())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_web_addresses_are_opened() {
        for bad in ["file:///etc/passwd", "calc.exe", "javascript:alert(1)", ""] {
            assert!(super::open(bad).is_err(), "{bad}");
        }
    }
}
