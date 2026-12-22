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
        // `cmd` would treat these as its own operators (`&calc` would run a
        // program), so such an address is refused. Before, `cmd` cut the
        // address at the first `&` anyway.
        if url.contains(['&', '|', '<', '>', '^', '%', '"']) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("can't pass this address to cmd: {url}"),
            ));
        }
        // CREATE_NO_WINDOW: a GUI app has no console, so without it `cmd`
        // flashes a console window on the screen.
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(CREATE_NO_WINDOW)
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

    #[cfg(target_os = "windows")]
    #[test]
    fn cmd_operators_are_refused_on_windows() {
        for bad in [
            "https://x.test/&calc.exe",
            "https://x.test/|calc",
            "https://x.test/%PATH%",
        ] {
            assert!(super::open(bad).is_err(), "{bad}");
        }
    }
}
