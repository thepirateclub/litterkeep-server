//! Роль SMTP listener-а: AUTH и приём входящей почты без аутентификации.

/// Политика SMTP-сессии по отношению к AUTH и неаутентифицированной почте.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SmtpRole {
    /// Только submission: после TLS требуется AUTH.
    Submission,
    /// Только входящий MX: AUTH не предлагается, почта принимается без него.
    Inbound,
    /// Общий listener: AUTH предлагается после TLS, входящая почта принимается без него.
    Combined,
}

impl SmtpRole {
    /// Предлагается ли AUTH PLAIN после TLS.
    pub(super) fn offers_auth(self) -> bool {
        matches!(self, Self::Submission | Self::Combined)
    }

    /// Принимается ли почта без аутентификации от внешнего MTA.
    pub(super) fn accepts_inbound(self) -> bool {
        matches!(self, Self::Inbound | Self::Combined)
    }

    /// Требуется ли аутентификация для MAIL/RCPT/DATA при данном TLS.
    pub(super) fn requires_authentication(self, tls: bool) -> bool {
        matches!(self, Self::Submission) && tls
    }
}
