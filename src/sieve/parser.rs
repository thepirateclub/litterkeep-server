//! Рекурсивный parser начального совместимого подмножества Sieve.

use super::address_options;
use super::ast::{
    Action, Capability, Command, Comparator, Condition, EnvelopePart, EnvelopePartSelector,
    MatchType, Script, StringMatch,
};
use super::keywords::{CapabilityWord, CommandWord, ComparatorWord, MatchTag, TestWord};
use super::lexer::Token;
use super::parser_values::{
    atom, expect, octet_string_list, one_octet_string, one_string, string_list, terminated_strings,
};
#[path = "parser_actions.rs"]
mod actions;
#[path = "parser_body.rs"]
mod body_parser;
#[path = "parser_size.rs"]
mod size_parser;
#[path = "parser_string_test.rs"]
mod string_test_parser;
use std::collections::VecDeque;

pub(super) fn parse(tokens: Vec<Token>) -> Result<Script, &'static str> {
    let mut input: VecDeque<Token> = tokens.into();
    let mut requires = Vec::new();
    let mut commands = Vec::new();
    while let Some(token) = input.pop_front() {
        let Token::Atom(word) = token else {
            return Err("sieve command expected");
        };
        match CommandWord::parse(&word) {
            CommandWord::Require => {
                // RFC 5228 разрешает require только до первого действия или if.
                if !commands.is_empty() {
                    return Err("sieve require must precede commands");
                }
                requires.extend(terminated_strings(&mut input)?.into_iter().map(capability))
            }
            CommandWord::If => commands.push(if_command(&mut input)?),
            command => action(command, &mut input, &mut commands)?,
        }
    }
    Ok(Script { requires, commands })
}

fn capability(value: String) -> Capability {
    match CapabilityWord::parse(&value) {
        CapabilityWord::FileInto => Capability::FileInto,
        CapabilityWord::Copy => Capability::Copy,
        CapabilityWord::Subaddress => Capability::Subaddress,
        CapabilityWord::Envelope => Capability::Envelope,
        CapabilityWord::Vacation => Capability::Vacation,
        CapabilityWord::VacationSeconds => Capability::VacationSeconds,
        CapabilityWord::Variables => Capability::Variables,
        CapabilityWord::EncodedCharacter => Capability::EncodedCharacter,
        CapabilityWord::Mailbox => Capability::Mailbox,
        CapabilityWord::Imap4Flags => Capability::Imap4Flags,
        CapabilityWord::MboxMetadata => Capability::MboxMetadata,
        CapabilityWord::SpecialUse => Capability::SpecialUse,
        CapabilityWord::Body => Capability::Body,
        CapabilityWord::Reject => Capability::Reject,
        CapabilityWord::Ereject => Capability::Ereject,
        CapabilityWord::MailboxId => Capability::MailboxId,
        _ => Capability::Unsupported(value),
    }
}

fn if_command(input: &mut VecDeque<Token>) -> Result<Command, &'static str> {
    let condition = condition(input)?;
    let then_commands = block(input)?;
    let else_commands = alternative(input)?;
    Ok(Command::If {
        condition,
        then_commands,
        else_commands,
    })
}

/// Представляет `elsif` как вложенный typed If в единственной else-ветви.
///
/// Executor уже умеет рекурсивно исполнять `Command::If`, поэтому такой AST
/// не создаёт второй алгоритм выбора ветви и сохраняет общий лимит команд.
fn alternative(input: &mut VecDeque<Token>) -> Result<Vec<Command>, &'static str> {
    match input.front() {
        Some(Token::Atom(word)) if CommandWord::parse(word) == CommandWord::Else => {
            let _ = input.pop_front();
            block(input)
        }
        Some(Token::Atom(word)) if CommandWord::parse(word) == CommandWord::Elsif => {
            let _ = input.pop_front();
            Ok(vec![if_command(input)?])
        }
        _ => Ok(Vec::new()),
    }
}

fn block(input: &mut VecDeque<Token>) -> Result<Vec<Command>, &'static str> {
    expect(input, Token::OpenBlock)?;
    let mut commands = Vec::new();
    loop {
        match input.pop_front() {
            Some(Token::CloseBlock) => return Ok(commands),
            Some(Token::Atom(word)) => action(CommandWord::parse(&word), input, &mut commands)?,
            _ => return Err("invalid sieve block"),
        }
    }
}

fn action(
    word: CommandWord,
    input: &mut VecDeque<Token>,
    output: &mut Vec<Command>,
) -> Result<(), &'static str> {
    let action = match word {
        CommandWord::Keep => actions::keep(input)?,
        CommandWord::Discard => Action::Discard,
        CommandWord::Stop => Action::Stop,
        CommandWord::FileInto => actions::fileinto(input)?,
        CommandWord::SetFlag => actions::flag_action(input, Action::SetFlag)?,
        CommandWord::AddFlag => actions::flag_action(input, Action::AddFlag)?,
        CommandWord::RemoveFlag => actions::flag_action(input, Action::RemoveFlag)?,
        CommandWord::Redirect => actions::redirect(input)?,
        CommandWord::Vacation => actions::vacation(input)?,
        CommandWord::Reject => Action::Reject(actions::reject(input)?),
        CommandWord::Ereject => Action::Ereject(actions::reject(input)?),
        CommandWord::Set => actions::set(input)?,
        CommandWord::If => {
            output.push(if_command(input)?);
            return Ok(());
        }
        _ => return Err("unsupported sieve command"),
    };
    expect(input, Token::Semicolon)?;
    output.push(Command::Action(action));
    Ok(())
}

fn condition(input: &mut VecDeque<Token>) -> Result<Condition, &'static str> {
    let word = atom(input)?;
    match TestWord::parse(&word) {
        TestWord::True => Ok(Condition::True),
        TestWord::False => Ok(Condition::False),
        TestWord::Header => header(input),
        TestWord::Address => address(input),
        TestWord::Envelope => envelope(input),
        TestWord::Exists => Ok(Condition::Exists {
            names: string_list(input)?,
        }),
        TestWord::Size => size_parser::parse(input),
        TestWord::String => string_test_parser::parse(input),
        TestWord::Body => body_parser::parse(input),
        TestWord::HasFlag => has_flag(input),
        TestWord::MailboxExists => Ok(Condition::MailboxExists(one_octet_string(input)?)),
        TestWord::MailboxIdExists => Ok(Condition::MailboxIdExists(octet_string_list(input)?)),
        TestWord::Metadata => metadata(input),
        TestWord::MetadataExists => metadata_exists(input),
        TestWord::SpecialUseExists => special_use_exists(input),
        TestWord::Not => Ok(Condition::Not(Box::new(condition(input)?))),
        TestWord::AllOf => conditions(input, Condition::AllOf),
        TestWord::AnyOf => conditions(input, Condition::AnyOf),
        _ => Err("unsupported sieve test"),
    }
}

/// RFC 5490 `metadata` использует match-tags до positional strings.
fn metadata(input: &mut VecDeque<Token>) -> Result<Condition, &'static str> {
    let (match_type, comparator) = match_options(input)?;
    let mailbox = one_octet_string(input)?;
    let annotation = one_octet_string(input)?;
    Ok(Condition::Metadata {
        mailbox,
        annotation,
        matcher: StringMatch {
            match_type,
            comparator,
            keys: octet_string_list(input)?,
        },
    })
}

/// RFC 5490 `metadataexists` принимает mailbox и список annotation-names.
fn metadata_exists(input: &mut VecDeque<Token>) -> Result<Condition, &'static str> {
    Ok(Condition::MetadataExists {
        mailbox: one_octet_string(input)?,
        annotations: octet_string_list(input)?,
    })
}

/// RFC 8579 `specialuse_exists` допускает необязательный mailbox.
fn special_use_exists(input: &mut VecDeque<Token>) -> Result<Condition, &'static str> {
    let mailbox = match (input.front(), input.get(1)) {
        (Some(Token::String(_)), Some(Token::String(_) | Token::OpenList)) => {
            Some(one_octet_string(input)?)
        }
        _ => None,
    };
    Ok(Condition::SpecialUseExists {
        mailbox,
        attributes: octet_string_list(input)?,
    })
}

/// RFC 5232 `hasflag` принимает только match-type теги без comparator.
fn has_flag(input: &mut VecDeque<Token>) -> Result<Condition, &'static str> {
    let mut match_type = MatchType::Is;
    let mut has_kind = false;
    while let Some(Token::Atom(tag)) = input.front() {
        match (MatchTag::parse(tag), has_kind) {
            (MatchTag::Is, false) => {
                let _ = input.pop_front();
                match_type = MatchType::Is;
                has_kind = true;
            }
            (MatchTag::Contains, false) => {
                let _ = input.pop_front();
                match_type = MatchType::Contains;
                has_kind = true;
            }
            (MatchTag::Matches, false) => {
                let _ = input.pop_front();
                match_type = MatchType::Matches;
                has_kind = true;
            }
            (MatchTag::Unknown, _) if tag.starts_with(':') => {
                return Err("unsupported sieve hasflag tag");
            }
            _ => break,
        }
    }
    Ok(Condition::HasFlag {
        match_type,
        flags: octet_string_list(input)?,
    })
}

fn header(input: &mut VecDeque<Token>) -> Result<Condition, &'static str> {
    let (match_type, comparator) = match_options(input)?;
    Ok(Condition::Header {
        names: string_list(input)?,
        matcher: StringMatch {
            match_type,
            comparator,
            keys: octet_string_list(input)?,
        },
    })
}

fn address(input: &mut VecDeque<Token>) -> Result<Condition, &'static str> {
    let (part, match_type, comparator) = address_options::parse(input)?;
    Ok(Condition::Address {
        names: string_list(input)?,
        part,
        matcher: StringMatch {
            match_type,
            comparator,
            keys: octet_string_list(input)?,
        },
    })
}

/// Разбирает SMTP MAIL FROM/RCPT TO selector-ы и общий match contract.
fn envelope(input: &mut VecDeque<Token>) -> Result<Condition, &'static str> {
    let (part, match_type, comparator) = address_options::parse(input)?;
    let parts = string_list(input)?
        .into_iter()
        .map(envelope_part_selector)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Condition::Envelope {
        parts,
        part,
        matcher: StringMatch {
            match_type,
            comparator,
            keys: octet_string_list(input)?,
        },
    })
}

/// Переводит wire selector в enum до передачи теста executor-у.
fn envelope_part_selector(value: String) -> Result<EnvelopePartSelector, &'static str> {
    match super::keywords::EnvelopePartWord::parse(&value) {
        super::keywords::EnvelopePartWord::From => {
            Ok(EnvelopePartSelector::Static(EnvelopePart::From))
        }
        super::keywords::EnvelopePartWord::To => Ok(EnvelopePartSelector::Static(EnvelopePart::To)),
        super::keywords::EnvelopePartWord::Unknown if value.contains("${") => {
            Ok(EnvelopePartSelector::Variable(value))
        }
        super::keywords::EnvelopePartWord::Unknown => Err("unsupported sieve envelope part"),
    }
}

/// Состояние разобранных match-tags, общее для строковых tests.
pub(super) struct MatchOptions {
    kind: MatchType,
    comparator: Comparator,
    has_kind: bool,
    has_comparator: bool,
}

impl MatchOptions {
    /// Начинает разбор с RFC 5228 defaults :is и i;ascii-casemap.
    pub(super) fn new() -> Self {
        Self {
            kind: MatchType::Is,
            comparator: Comparator::AsciiCasemap,
            has_kind: false,
            has_comparator: false,
        }
    }

    /// Поглощает текущий atom, только когда это поддерживаемый match-tag.
    ///
    /// false оставляет atom на месте: вызывающий разбор решает, его ли это
    /// extension-tag или ошибка грамматики.
    pub(super) fn parse_tag(&mut self, input: &mut VecDeque<Token>) -> Result<bool, &'static str> {
        let Some(Token::Atom(tag)) = input.front() else {
            return Ok(false);
        };
        let parsed = MatchTag::parse(tag);
        let unknown_tag = matches!(parsed, MatchTag::Unknown) && tag.starts_with(':');
        match (parsed, self.has_kind, self.has_comparator) {
            (MatchTag::Is, false, _) => {
                let _ = input.pop_front();
                self.kind = MatchType::Is;
                self.has_kind = true;
                Ok(true)
            }
            (MatchTag::Contains, false, _) => {
                let _ = input.pop_front();
                self.kind = MatchType::Contains;
                self.has_kind = true;
                Ok(true)
            }
            (MatchTag::Matches, false, _) => {
                let _ = input.pop_front();
                self.kind = MatchType::Matches;
                self.has_kind = true;
                Ok(true)
            }
            (MatchTag::Comparator, _, false) => {
                let _ = input.pop_front();
                self.comparator = parse_comparator(&one_string(input)?)?;
                self.has_comparator = true;
                Ok(true)
            }
            (MatchTag::Unknown, _, _) if unknown_tag => Err("unsupported sieve match tag"),
            _ => Ok(false),
        }
    }

    /// Возвращает выбранные match-type и comparator.
    pub(super) fn finish(self) -> (MatchType, Comparator) {
        (self.kind, self.comparator)
    }
}

/// Разбирает разрешённые match-tags без смешивания с аргументами test-а.
pub(super) fn match_options(
    input: &mut VecDeque<Token>,
) -> Result<(MatchType, Comparator), &'static str> {
    let mut options = MatchOptions::new();
    while options.parse_tag(input)? {}
    Ok(options.finish())
}

fn parse_comparator(value: &str) -> Result<Comparator, &'static str> {
    match ComparatorWord::parse(value) {
        ComparatorWord::AsciiCasemap => Ok(Comparator::AsciiCasemap),
        ComparatorWord::Octet => Ok(Comparator::Octet),
        ComparatorWord::Unknown if value.contains("${") => {
            Ok(Comparator::Variable(value.to_owned()))
        }
        _ => Err("unsupported sieve comparator"),
    }
}

fn conditions(
    input: &mut VecDeque<Token>,
    make: fn(Vec<Condition>) -> Condition,
) -> Result<Condition, &'static str> {
    expect(input, Token::OpenTestList)?;
    let mut values = Vec::new();
    values.push(condition(input)?);
    loop {
        match input.front() {
            Some(Token::CloseTestList) => {
                let _ = input.pop_front();
                return Ok(make(values));
            }
            Some(Token::Comma) => {
                let _ = input.pop_front();
                values.push(condition(input)?);
            }
            _ => return Err("invalid sieve test-list separator"),
        }
    }
}
