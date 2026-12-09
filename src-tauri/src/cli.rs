use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenRequest {
    pub path: Option<String>,
    pub select: Option<String>,
    pub shell_open: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaunchRequest {
    pub open: OpenRequest,
    pub restore_shell: bool,
    pub enable_shell: bool,
}

impl LaunchRequest {
    pub fn from_env() -> Self {
        Self::from_args(std::env::args().skip(1))
    }

    pub fn from_args<I>(args: I) -> Self
    where
        I: IntoIterator<Item = String>,
    {
        let mut request = LaunchRequest::default();
        let mut args = args.into_iter().peekable();

        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--restore-shell" | "--disable-shell" => request.restore_shell = true,
                "--enable-shell" => request.enable_shell = true,
                "--shell-open" => request.open.shell_open = true,
                "--new-window" => {}
                "--select" => {
                    if let Some(value) = args.next().map(|value| clean_path(&value)).filter(|value| !value.is_empty()) {
                        request.open.select = Some(value);
                    }
                }
                "--open" | "--path" => {
                    if let Some(value) = args.next().map(|value| clean_path(&value)).filter(|value| !value.is_empty()) {
                        request.open.path = Some(value);
                    }
                }
                _ => {
                    if let Some(value) = arg
                        .strip_prefix("--select=")
                        .map(clean_path)
                        .filter(|value| !value.is_empty())
                    {
                        request.open.select = Some(value);
                    } else if let Some(value) = arg
                        .strip_prefix("--open=")
                        .map(clean_path)
                        .filter(|value| !value.is_empty())
                    {
                        request.open.path = Some(value);
                    } else if let Some(value) = arg
                        .strip_prefix("--path=")
                        .map(clean_path)
                        .filter(|value| !value.is_empty())
                    {
                        request.open.path = Some(value);
                    } else if !arg.starts_with('-') && request.open.path.is_none() {
                        let value = clean_path(&arg);
                        if !value.is_empty() {
                            request.open.path = Some(value);
                        }
                    }
                }
            }
        }

        if request.open.path.is_none() {
            request.open.path = request.open.select.clone();
        }

        request
    }
}

fn clean_path(value: &str) -> String {
    let trimmed = value.trim();
    let unquoted = trimmed
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(trimmed);
    unquoted.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> LaunchRequest {
        LaunchRequest::from_args(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn plain_folder_argument_is_a_path() {
        let request = parse(&[r"D:\some dir"]);
        assert_eq!(request.open.path.as_deref(), Some(r"D:\some dir"));
        assert!(!request.open.shell_open);
        assert!(!request.restore_shell);
    }

    #[test]
    fn quotes_around_the_shell_placeholder_are_removed() {
        let request = parse(&["--shell-open", "\"C:\\中文 目录\""]);
        assert_eq!(request.open.path.as_deref(), Some(r"C:\中文 目录"));
        assert!(request.open.shell_open);
    }

    #[test]
    fn select_implies_the_parent_path_when_no_path_is_given() {
        let request = parse(&["--select", r"C:\work\notes.txt"]);
        assert_eq!(request.open.path.as_deref(), Some(r"C:\work\notes.txt"));
        assert_eq!(request.open.select.as_deref(), Some(r"C:\work\notes.txt"));
    }

    #[test]
    fn equals_form_and_restore_flag_work() {
        let request = parse(&["--path=D:\\a", "--shell-open", "--restore-shell"]);
        assert_eq!(request.open.path.as_deref(), Some(r"D:\a"));
        assert!(request.open.shell_open);
        assert!(request.restore_shell);
        assert!(!request.enable_shell);
    }

    #[test]
    fn shell_management_flags_are_recognized() {
        let request = parse(&["--enable-shell"]);
        assert!(request.enable_shell);
        assert!(!request.restore_shell);

        let request = parse(&["--disable-shell"]);
        assert!(request.restore_shell);
        assert!(!request.enable_shell);
        assert!(!request.open.shell_open);
    }

    #[test]
    fn win_e_without_a_path_still_marks_shell_open() {
        let request = parse(&["--shell-open"]);
        assert_eq!(request.open.path, None);
        assert!(request.open.shell_open);
    }
}
