//! Проверки взаимоисключающих токенов профиля IMAP.

use super::*;

/// Строгий профиль не объявляет IMAP4rev2 и не смешивает два UTF-8 токена.
#[test]
fn profiles_select_exclusive_capabilities() {
    assert_eq!(Profile::Standard.utf8_capability(), "UTF8=ACCEPT");
    assert!(Profile::Standard.advertises_rev2());
    assert!(!Profile::Standard.is_utf8_only());
    assert_eq!(Profile::Utf8Only.utf8_capability(), "UTF8=ONLY");
    assert!(!Profile::Utf8Only.advertises_rev2());
    assert!(Profile::Utf8Only.is_utf8_only());
}
