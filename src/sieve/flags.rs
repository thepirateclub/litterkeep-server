//! Модель IMAP-флагов Sieve для RFC 5232 и `:flags` доставки.

use crate::mail_flags::{FlagMutation, KeywordFlag, MessageFlags, SystemFlag};
use crate::sieve::ast::MatchType;
use crate::sieve::matching::{self, MatchOutcome};
use std::collections::BTreeSet;

/// Набор флагов одного сообщения: системные флаги и пользовательские keywords.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FlagSet {
    pub system: MessageFlags,
    pub keywords: BTreeSet<KeywordFlag>,
}

impl FlagSet {
    /// Разбирает Sieve flag-list, отвергая имена вне IMAP-синтаксиса.
    pub fn parse(names: &[Vec<u8>]) -> Result<Self, &'static str> {
        let mut set = Self::default();
        for name in names {
            let text = std::str::from_utf8(name).map_err(|_| "sieve flag is not utf8")?;
            set.insert(text)?;
        }
        Ok(set)
    }

    fn insert(&mut self, name: &str) -> Result<(), &'static str> {
        match system_flag(name) {
            Some(flag) => {
                let operand = MessageFlags::from_flags([flag]);
                self.system = self.system.mutate(FlagMutation::Add, operand);
                Ok(())
            }
            None => {
                let keyword = KeywordFlag::parse(name).ok_or("unsupported sieve flag")?;
                self.keywords.insert(keyword);
                Ok(())
            }
        }
    }

    /// Применяет одну RFC 5232 операцию к текущему набору.
    pub fn apply(&mut self, mutation: FlagMutation, operand: &Self) {
        self.system = self.system.mutate(mutation, operand.system);
        match mutation {
            FlagMutation::Replace => self.keywords.clone_from(&operand.keywords),
            FlagMutation::Add => self.keywords.extend(operand.keywords.iter().cloned()),
            FlagMutation::Remove => self
                .keywords
                .retain(|item| !operand.keywords.contains(item)),
        }
    }

    /// Проверяет наличие одного флага по его каноническому имени.
    pub fn has(&self, name: &str) -> bool {
        match system_flag(name) {
            Some(flag) => self.system.contains(flag),
            None => {
                KeywordFlag::parse(name).is_some_and(|keyword| self.keywords.contains(&keyword))
            }
        }
    }

    /// Канонические имена всех установленных флагов.
    pub fn names(&self) -> Vec<String> {
        let mut values = Vec::new();
        for (flag, name) in SYSTEM_FLAGS {
            if self.system.contains(flag) {
                values.push((*name).to_owned());
            }
        }
        values.extend(
            self.keywords
                .iter()
                .map(|keyword| keyword.as_str().to_owned()),
        );
        values
    }

    /// RFC 5232 `hasflag`: `:is` требует все флаги, `:contains` хотя бы один.
    pub fn has_flag(&self, kind: &MatchType, names: &[Vec<u8>]) -> Result<bool, &'static str> {
        let mut matched = false;
        for name in names {
            let text = std::str::from_utf8(name).map_err(|_| "sieve flag is not utf8")?;
            let present = match kind {
                MatchType::Matches => self.matches_pattern(text)?,
                MatchType::Is | MatchType::Contains => self.has(text),
            };
            match kind {
                MatchType::Is if !present => return Ok(false),
                _ => matched |= present,
            }
        }
        Ok(matched)
    }

    fn matches_pattern(&self, pattern: &str) -> Result<bool, &'static str> {
        let matcher = crate::sieve::ast::StringMatch {
            match_type: MatchType::Matches,
            comparator: crate::sieve::ast::Comparator::Octet,
            keys: vec![pattern.as_bytes().to_vec()],
        };
        for name in self.names() {
            match matching::evaluate_octets(name.as_bytes(), &matcher) {
                Ok(MatchOutcome::NoMatch) => {}
                Ok(_) => return Ok(true),
                Err(_) => return Err("sieve flag matcher work limit exceeded"),
            }
        }
        Ok(false)
    }
}

const SYSTEM_FLAGS: [(SystemFlag, &str); 5] = [
    (SystemFlag::Answered, "\\Answered"),
    (SystemFlag::Flagged, "\\Flagged"),
    (SystemFlag::Deleted, "\\Deleted"),
    (SystemFlag::Seen, "\\Seen"),
    (SystemFlag::Draft, "\\Draft"),
];

/// Распознаёт системный флаг независимо от ASCII-регистра.
fn system_flag(name: &str) -> Option<SystemFlag> {
    match name.to_ascii_lowercase().as_str() {
        "\\answered" => Some(SystemFlag::Answered),
        "\\flagged" => Some(SystemFlag::Flagged),
        "\\deleted" => Some(SystemFlag::Deleted),
        "\\seen" => Some(SystemFlag::Seen),
        "\\draft" => Some(SystemFlag::Draft),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_list_parses_system_flags_and_keywords() {
        let set = FlagSet::parse(&[
            b"\\Seen".to_vec(),
            b"$Forwarded".to_vec(),
            b"\\SEEN".to_vec(),
        ])
        .expect("flags");
        assert!(set.has("\\Seen"));
        assert!(set.has("$forwarded"));
        assert_eq!(set.keywords.len(), 1);
        assert!(FlagSet::parse(&[b"bad flag".to_vec()]).is_err());
        assert!(FlagSet::parse(&[b"\\Unknown".to_vec()]).is_err());
    }

    #[test]
    fn mutations_follow_rfc_5232_operations() {
        let mut set = FlagSet::parse(&[b"\\Seen".to_vec(), b"$A".to_vec()]).expect("flags");
        let operand = FlagSet::parse(&[b"\\Flagged".to_vec(), b"$B".to_vec()]).expect("flags");
        set.apply(FlagMutation::Add, &operand);
        assert!(set.has("\\Seen") && set.has("\\Flagged") && set.has("$B"));
        set.apply(
            FlagMutation::Remove,
            &FlagSet::parse(&[b"\\Seen".to_vec()]).expect("flags"),
        );
        assert!(!set.has("\\Seen"));
        set.apply(FlagMutation::Replace, &operand);
        assert_eq!(set.names(), vec!["\\Flagged".to_owned(), "$B".to_owned()]);
    }

    #[test]
    fn hasflag_distinguishes_is_contains_and_matches() {
        let set = FlagSet::parse(&[b"\\Seen".to_vec(), b"$Forwarded".to_vec()]).expect("flags");
        assert!(
            set.has_flag(
                &MatchType::Is,
                &[b"\\Seen".to_vec(), b"$forwarded".to_vec()]
            )
            .expect("is")
        );
        assert!(
            !set.has_flag(&MatchType::Is, &[b"\\Seen".to_vec(), b"\\Flagged".to_vec()])
                .expect("is")
        );
        assert!(
            set.has_flag(
                &MatchType::Contains,
                &[b"\\Flagged".to_vec(), b"\\Seen".to_vec()]
            )
            .expect("contains")
        );
        assert!(
            set.has_flag(&MatchType::Matches, &[b"$FOR*".to_vec()])
                .expect("matches")
        );
        assert!(
            !set.has_flag(&MatchType::Matches, &[b"$OTHER*".to_vec()])
                .expect("matches")
        );
    }
}
