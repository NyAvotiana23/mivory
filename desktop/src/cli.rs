use std::path::PathBuf;

/// Arguments de lancement (F-SET-05). Parse a la main, pas de clap.
#[derive(Debug, Clone, Default)]
pub struct Cli {
    pub minimized: bool,
    pub no_widget: bool,
    pub safe_mode: bool,
    pub data_dir: Option<PathBuf>,
    pub log_level: Option<String>,
}

impl Cli {
    pub fn parse() -> Self {
        Self::parse_from(std::env::args().skip(1))
    }

    pub fn parse_from<I: IntoIterator<Item = String>>(args: I) -> Self {
        let mut cli = Cli::default();
        let mut it = args.into_iter();
        while let Some(a) = it.next() {
            let (name, inline) = match a.split_once('=') {
                Some((n, v)) => (n.to_string(), Some(v.to_string())),
                None => (a, None),
            };
            match name.as_str() {
                "--minimized" => cli.minimized = true,
                "--no-widget" => cli.no_widget = true,
                "--safe-mode" => cli.safe_mode = true,
                "--data-dir" => cli.data_dir = inline.or_else(|| it.next()).map(PathBuf::from),
                "--log-level" => cli.log_level = inline.or_else(|| it.next()),
                _ => {}
            }
        }
        cli
    }

    /// Le widget est-il autorise a s'afficher (--no-widget / --safe-mode) ?
    pub fn widget_allowed(&self) -> bool {
        !self.no_widget && !self.safe_mode
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flags() {
        let c = Cli::parse_from(
            ["--minimized", "--data-dir", "C:\\x", "--log-level=debug", "--safe-mode"]
                .map(String::from),
        );
        assert!(c.minimized && c.safe_mode && !c.widget_allowed());
        assert_eq!(c.data_dir, Some(PathBuf::from("C:\\x")));
        assert_eq!(c.log_level.as_deref(), Some("debug"));
    }
}
