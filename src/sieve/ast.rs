//! AST ограниченного профиля Sieve без привязки к файловому хранилищу.

/// Проверенный script, готовый для bounded execution.
#[derive(Debug, Eq, PartialEq)]
pub struct Script {
    pub requires: Vec<Capability>,
    pub commands: Vec<Command>,
}

/// Возможность, заявленная script-ом до static validation.
#[derive(Debug, Eq, PartialEq)]
pub enum Capability {
    FileInto,
    Copy,
    Subaddress,
    Envelope,
    Vacation,
    VacationSeconds,
    Variables,
    EncodedCharacter,
    Mailbox,
    Imap4Flags,
    /// RFC 5490 mailbox metadata tests.
    MboxMetadata,
    /// RFC 8579 special-use mailbox test and fileinto argument.
    SpecialUse,
    /// RFC 5173 body test.
    Body,
    /// RFC 5429 reject action.
    Reject,
    /// RFC 5429 extended reject action.
    Ereject,
    /// RFC 9042 mailboxid: fileinto :mailboxid и mailboxidexists.
    MailboxId,
    Unsupported(String),
}

/// Поле SMTP envelope, доступное базовому Sieve test `envelope`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EnvelopePart {
    From,
    To,
}

/// Сохраняет envelope-part string до момента динамической оценки RFC 5229.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EnvelopePartSelector {
    Static(EnvelopePart),
    Variable(String),
}

/// Верхнеуровневая команда языка.
#[derive(Debug, Eq, PartialEq)]
pub enum Command {
    Action(Action),
    If {
        condition: Condition,
        then_commands: Vec<Command>,
        else_commands: Vec<Command>,
    },
}

/// Действие не пишет в Store, а описывает намерение delivery transaction.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action {
    Keep,
    /// RFC 5232 `keep :flags <flag-list>`.
    KeepFlags(Vec<Vec<u8>>),
    Discard,
    FileInto(FileIntoAction),
    Redirect(Vec<u8>),
    RedirectCopy(Vec<u8>),
    /// RFC 5232 flag actions, применяемые к текущему состоянию доставки.
    SetFlag(Vec<Vec<u8>>),
    AddFlag(Vec<Vec<u8>>),
    RemoveFlag(Vec<Vec<u8>>),
    Vacation(VacationAction),
    /// RFC 5429 reject: reason остаётся octets до UTF-8 границы.
    Reject(Vec<u8>),
    /// RFC 5429 ereject: reason остаётся octets до UTF-8 границы.
    Ereject(Vec<u8>),
    Set(SetAction),
    Stop,
}

/// Аргументы `fileinto`: mailbox и его optional tagged arguments.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileIntoAction {
    pub mailbox: Vec<u8>,
    /// RFC 8579 `:specialuse` attribute, раскрываемый при Variables.
    pub special_use: Option<Vec<u8>>,
    /// RFC 9042 `:mailboxid` OBJECTID, раскрываемый при Variables.
    pub mailbox_id: Option<Vec<u8>>,
    pub copy: bool,
    pub create: bool,
    pub flags: Option<Vec<Vec<u8>>>,
}

/// Typed RFC 5229 `set` action с constant name и строкой значения.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetAction {
    pub name: String,
    pub value: Vec<u8>,
    pub modifiers: Vec<VariableModifier>,
}

/// RFC 5229 modifier, сохранённый в parsed `set` action.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum VariableModifier {
    Lower,
    Upper,
    LowerFirst,
    UpperFirst,
    QuoteWildcard,
    Length,
}

/// Параметры RFC 5230; reason хранится как octets до MIME/text обработки.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VacationAction {
    pub interval: Option<VacationInterval>,
    pub subject: Option<Vec<u8>>,
    pub from: Option<Vec<u8>>,
    pub addresses: Vec<Vec<u8>>,
    pub mime: bool,
    pub handle: Option<Vec<u8>>,
    pub reason: Vec<u8>,
}

/// Интервал RFC 5230 либо уточняющий интервал RFC 6131.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VacationInterval {
    Days(u64),
    Seconds(u64),
}

/// Предикат, вычисляемый исключительно на MIME headers.
#[derive(Debug, Eq, PartialEq)]
pub enum Condition {
    True,
    False,
    Header {
        names: Vec<String>,
        matcher: StringMatch,
    },
    Address {
        names: Vec<String>,
        part: AddressPart,
        matcher: StringMatch,
    },
    Envelope {
        parts: Vec<EnvelopePartSelector>,
        part: AddressPart,
        matcher: StringMatch,
    },
    String {
        sources: Vec<Vec<u8>>,
        matcher: StringMatch,
    },
    /// RFC 5173 body test с выбранной проекцией тела письма.
    Body {
        transform: BodyTransform,
        matcher: StringMatch,
    },
    Exists {
        names: Vec<String>,
    },
    Size {
        relation: SizeRelation,
        limit: usize,
    },
    /// RFC 5490 `mailboxexists`.
    MailboxExists(Vec<u8>),
    /// RFC 9042 `mailboxidexists`: все строки являются MAILBOXID личных ящиков.
    MailboxIdExists(Vec<Vec<u8>>),
    /// RFC 5490 `metadata`: значение annotation против key-list.
    Metadata {
        mailbox: Vec<u8>,
        annotation: Vec<u8>,
        matcher: StringMatch,
    },
    /// RFC 5490 `metadataexists`: все перечисленные аннотации существуют.
    MetadataExists {
        mailbox: Vec<u8>,
        annotations: Vec<Vec<u8>>,
    },
    /// RFC 8579 `specialuse_exists`: атрибуты ящика или любого ящика владельца.
    SpecialUseExists {
        mailbox: Option<Vec<u8>>,
        attributes: Vec<Vec<u8>>,
    },
    /// RFC 5232 `hasflag`.
    HasFlag {
        match_type: MatchType,
        flags: Vec<Vec<u8>>,
    },
    Not(Box<Condition>),
    AllOf(Vec<Condition>),
    AnyOf(Vec<Condition>),
}

/// Тип сравнения строк, выбранный в Sieve-скрипте до исполнения.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MatchType {
    Is,
    Contains,
    Matches,
}

/// Явная политика сравнения, не зависящая от locale сервера.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Comparator {
    AsciiCasemap,
    Octet,
    /// RFC 5229 string-argument comparator, раскрываемый при оценке test-а.
    Variable(String),
}

/// Проекция RFC 5173 тела письма до сравнения с key-list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BodyTransform {
    Raw,
    Content(Vec<Vec<u8>>),
    Text,
}

/// Одна typed match-спецификация с ограниченным набором ключей.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StringMatch {
    pub match_type: MatchType,
    pub comparator: Comparator,
    pub keys: Vec<Vec<u8>>,
}

/// Направление сравнения размера исходного сообщения в октетах.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SizeRelation {
    Over,
    Under,
}

/// Выбираемая Sieve-проекция mailbox из address header.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AddressPart {
    All,
    LocalPart,
    Domain,
    User,
    Detail,
}
