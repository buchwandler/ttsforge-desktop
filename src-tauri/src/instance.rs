#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenCommand {
    Show,
    Speak,
    Documents,
    Audiobooks,
    Settings,
}

impl OpenCommand {
    pub fn parse_args(args: &[String]) -> Option<Self> {
        args.iter().skip(1).find_map(|argument| {
            let command = argument.strip_prefix("--command=").unwrap_or(argument);
            match command {
                "show" => Some(Self::Show),
                "speak" => Some(Self::Speak),
                "documents" => Some(Self::Documents),
                "audiobooks" => Some(Self::Audiobooks),
                "settings" => Some(Self::Settings),
                _ => None,
            }
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Show => "show",
            Self::Speak => "speak",
            Self::Documents => "documents",
            Self::Audiobooks => "audiobooks",
            Self::Settings => "settings",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OpenCommand;

    #[test]
    fn accepts_only_allowlisted_second_instance_commands() {
        let args = vec!["ttsforge".into(), "--command=documents".into()];
        assert_eq!(OpenCommand::parse_args(&args), Some(OpenCommand::Documents));
        let unsafe_args = vec!["ttsforge".into(), "--text=private content".into()];
        assert_eq!(OpenCommand::parse_args(&unsafe_args), None);
    }
}
