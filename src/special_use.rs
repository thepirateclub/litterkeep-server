//! RFC 6154/8579 special-use атрибуты ящиков, общие для IMAP, Store и Sieve.

/// Типизированная семантика стандартной папки.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpecialUse {
    Inbox,
    Sent,
    Drafts,
    Trash,
    Junk,
    Archive,
}

impl SpecialUse {
    /// Разбирает поддерживаемый IMAP атрибут без учёта ASCII-регистра.
    pub fn parse_attribute(value: &str) -> Option<Self> {
        match value.to_ascii_uppercase().as_str() {
            "\\SENT" => Some(Self::Sent),
            "\\DRAFTS" => Some(Self::Drafts),
            "\\TRASH" => Some(Self::Trash),
            "\\JUNK" => Some(Self::Junk),
            "\\ARCHIVE" => Some(Self::Archive),
            _ => None,
        }
    }

    /// Возвращает wire-атрибут записи; INBOX не является special-use атрибутом.
    pub fn wire_attribute(self) -> Option<&'static str> {
        match self {
            Self::Inbox => None,
            Self::Sent => Some("\\Sent"),
            Self::Drafts => Some("\\Drafts"),
            Self::Trash => Some("\\Trash"),
            Self::Junk => Some("\\Junk"),
            Self::Archive => Some("\\Archive"),
        }
    }

    /// Синтаксис use-attr RFC 6154 §6: "\\" atom или расширение "\\" atom.
    pub fn valid_attribute_syntax(value: &str) -> bool {
        let Some(atom) = value.strip_prefix('\\') else {
            return false;
        };
        !atom.is_empty() && atom.bytes().all(atom_char)
    }
}

fn atom_char(byte: u8) -> bool {
    (0x21..=0x7e).contains(&byte)
        && !matches!(byte, b'"' | b'(' | b')' | b'{' | b'%' | b'*' | b'\\' | b']')
}
