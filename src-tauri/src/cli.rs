#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchTarget {
    Capsule(String),
    Games,
}

#[derive(Debug, Clone)]
pub struct CliRequest {
    pub target: Option<LaunchTarget>,
    pub silent: bool,
}

pub fn parse_cli_args<I, S>(args: I) -> CliRequest
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let tokens: Vec<String> = args.into_iter().map(|s| s.as_ref().to_string()).collect();
    let mut mode: Option<String> = None;
    let mut id: Option<String> = None;
    let mut silent = false;

    let mut i = 0;
    while i < tokens.len() {
        let arg = tokens[i].trim();
        if let Some(val) = arg.strip_prefix("--mode=") {
            mode = Some(val.trim().to_lowercase());
        } else if arg == "--mode" {
            if let Some(next) = tokens.get(i + 1) {
                mode = Some(next.trim().to_lowercase());
                i += 1;
            }
        } else if let Some(val) = arg.strip_prefix("--id=") {
            id = Some(val.trim().to_lowercase());
        } else if arg == "--id" {
            if let Some(next) = tokens.get(i + 1) {
                id = Some(next.trim().to_lowercase());
                i += 1;
            }
        } else if arg == "--silent" || arg == "--minimized" {
            silent = true;
        }
        i += 1;
    }

    let target = match mode.as_deref() {
        Some("games") | Some("hub") => Some(LaunchTarget::Games),
        Some("capsule") => {
            let capsule_id = id.filter(|s| !s.is_empty()).unwrap_or_else(|| "main".to_string());
            Some(LaunchTarget::Capsule(capsule_id))
        }
        _ => id
            .filter(|s| !s.is_empty())
            .map(LaunchTarget::Capsule),
    };

    CliRequest { target, silent }
}
