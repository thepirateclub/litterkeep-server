//! Ограниченное octet-хранилище и однопроходное раскрытие Sieve Variables.

use std::collections::HashMap;

#[path = "variables/modifier.rs"]
mod modifier;
#[path = "variables/namespace.rs"]
mod namespace;
pub use super::ast::VariableModifier;

/// RFC 5229 требует поддержку как минимум 128 различных имён.
pub const MAX_VARIABLES: usize = 128;
/// Минимальная длина имени, которую обязан поддержать сервер.
pub const MAX_VARIABLE_NAME_CHARS: usize = 32;
/// RFC 5229 задаёт минимум 4000 символов на значение переменной.
pub const MAX_VARIABLE_VALUE_CHARS: usize = 4_000;
/// Локальный предел раскрытой строки защищает от раздувания повторными ссылками.
pub const MAX_EXPANDED_STRING_CHARS: usize = 65_536;

/// Причина отказа при записи в ограниченное хранилище Variables.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VariableError {
    InvalidName,
    TooManyVariables,
    ExpansionLimit,
    UnsupportedNamespace,
    InvalidIndex,
    InvalidModifiers,
}

/// Per-script именованные octet-значения с ASCII-регистронезависимыми именами.
#[derive(Default)]
pub struct VariableStore {
    values: HashMap<String, Vec<u8>>,
}

impl VariableStore {
    /// Проверяет имя до публикации скрипта, как требует RFC 5229 §4.
    pub fn validate_name(name: &str) -> Result<(), VariableError> {
        match valid_name(name) {
            true => Ok(()),
            false => Err(VariableError::InvalidName),
        }
    }

    /// Проверяет конфликт modifiers на этапе валидации Sieve script.
    pub fn validate_modifiers(modifiers: &[VariableModifier]) -> Result<(), VariableError> {
        modifier::validate_unique_groups(modifiers)
    }

    /// Проверяет namespace references до публикации исполняемого script-а.
    pub fn validate_namespace_references(value: &str) -> Result<(), VariableError> {
        namespace::validate_references(value.as_bytes())
    }

    /// Проверяет namespace references в произвольных octets без UTF-8 roundtrip.
    pub fn validate_namespace_references_octets(value: &[u8]) -> Result<(), VariableError> {
        namespace::validate_references(value)
    }

    /// Сохраняет octet-значение, обрезая его по символам до RFC-минимума 4000.
    pub fn set(&mut self, name: &str, value: &[u8]) -> Result<(), VariableError> {
        Self::validate_name(name)?;
        let key = name.to_ascii_lowercase();
        if !self.values.contains_key(&key) && self.values.len() >= MAX_VARIABLES {
            return Err(VariableError::TooManyVariables);
        }
        self.values
            .insert(key, truncate_chars(value, MAX_VARIABLE_VALUE_CHARS));
        Ok(())
    }

    /// Применяет RFC 5229 modifiers до записи значения в переменную.
    pub fn set_modified(
        &mut self,
        name: &str,
        value: &[u8],
        modifiers: &[VariableModifier],
    ) -> Result<(), VariableError> {
        let modified = modifier::apply(value, modifiers)?;
        self.set(name, &modified)
    }

    /// Раскрывает текущие ссылки, применяет modifiers и лишь затем сохраняет.
    pub fn set_expanded(
        &mut self,
        name: &str,
        source: &[u8],
        captures: &[Vec<u8>],
        modifiers: &[VariableModifier],
    ) -> Result<(), VariableError> {
        Self::validate_name(name)?;
        let expanded = self.expand(source, captures)?;
        self.set_modified(name, &expanded, modifiers)
    }

    /// Возвращает значение без различия регистра ASCII в имени.
    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.values
            .get(&name.to_ascii_lowercase())
            .map(Vec::as_slice)
    }

    /// Раскрывает ссылки ровно одним проходом; неизвестные имена дают пустую строку.
    pub fn expand(&self, source: &[u8], captures: &[Vec<u8>]) -> Result<Vec<u8>, VariableError> {
        let mut output = Vec::with_capacity(source.len());
        let mut output_chars = 0_usize;
        let mut remaining = source;
        while let Some(marker) = find_marker(remaining) {
            let Some(prefix) = remaining.get(..marker) else {
                return Ok(output);
            };
            push_bounded(&mut output, &mut output_chars, prefix)?;
            let Some(after_marker) = remaining.get(marker.saturating_add(2)..) else {
                push_bounded(&mut output, &mut output_chars, remaining)?;
                return Ok(output);
            };
            let Some(end) = after_marker.iter().position(|byte| *byte == b'}') else {
                let Some(tail) = remaining.get(marker..) else {
                    return Ok(output);
                };
                push_bounded(&mut output, &mut output_chars, tail)?;
                return Ok(output);
            };
            let Some(reference) = after_marker.get(..end) else {
                return Ok(output);
            };
            match resolve(reference, &self.values, captures)? {
                Some(value) => push_bounded(&mut output, &mut output_chars, value)?,
                None => {
                    // Сохраняем некорректный префикс, затем ищем вложенную ссылку.
                    push_bounded(&mut output, &mut output_chars, b"${")?;
                    remaining = after_marker;
                    continue;
                }
            }
            let Some(next) = after_marker.get(end.saturating_add(1)..) else {
                return Ok(output);
            };
            remaining = next;
        }
        push_bounded(&mut output, &mut output_chars, remaining)?;
        Ok(output)
    }
}

/// Проверяет identifier из RFC 5228: ASCII-буква или подчёркивание, затем буквы, цифры, подчёркивание.
fn valid_name(name: &str) -> bool {
    if name.chars().count() > MAX_VARIABLE_NAME_CHARS {
        return false;
    }
    let mut characters = name.chars();
    match characters.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
}

/// Находит следующий маркер variable-ref в octet-строке.
fn find_marker(value: &[u8]) -> Option<usize> {
    value.windows(2).position(|window| window == b"${")
}

/// Дописывает octets в пределах локального expansion budget.
fn push_bounded(
    output: &mut Vec<u8>,
    output_chars: &mut usize,
    value: &[u8],
) -> Result<(), VariableError> {
    let next_count = output_chars.saturating_add(char_count(value));
    if next_count > MAX_EXPANDED_STRING_CHARS {
        return Err(VariableError::ExpansionLimit);
    }
    output.extend_from_slice(value);
    *output_chars = next_count;
    Ok(())
}

/// Возвращает пустой slice для корректной, но неизвестной ссылки.
fn resolve<'a>(
    reference: &[u8],
    values: &'a HashMap<String, Vec<u8>>,
    captures: &'a [Vec<u8>],
) -> Result<Option<&'a [u8]>, VariableError> {
    if reference.is_empty() {
        return Ok(None);
    }
    if reference.iter().all(|byte| byte.is_ascii_digit()) {
        let text = std::str::from_utf8(reference).map_err(|_| VariableError::InvalidIndex)?;
        let index = text
            .parse::<usize>()
            .map_err(|_| VariableError::InvalidIndex)?;
        let value = captures.get(index).map(Vec::as_slice).unwrap_or(b"");
        return Ok(Some(value));
    }
    let Ok(text) = std::str::from_utf8(reference) else {
        return Ok(None);
    };
    if !valid_name(text) {
        return match valid_namespace(text) {
            true => namespace::resolve(text).map(|value| value.map(str::as_bytes)),
            false => Ok(None),
        };
    }
    Ok(Some(
        values
            .get(&text.to_ascii_lowercase())
            .map(Vec::as_slice)
            .unwrap_or(b""),
    ))
}

/// Считает Unicode scalar values, а каждый некорректный octet считает символом.
fn char_count(input: &[u8]) -> usize {
    let mut index = 0_usize;
    let mut count = 0_usize;
    while index < input.len() {
        let width = next_char_len(input.get(index..).unwrap_or_default()).max(1);
        index = index.saturating_add(width);
        count = count.saturating_add(1);
    }
    count
}

/// Обрезает octets по границе символа, сохраняя целые UTF-8 последовательности.
fn truncate_chars(input: &[u8], limit: usize) -> Vec<u8> {
    let mut output = Vec::with_capacity(input.len());
    let mut index = 0_usize;
    let mut count = 0_usize;
    while index < input.len() && count < limit {
        let Some(tail) = input.get(index..) else {
            break;
        };
        let width = next_char_len(tail).max(1);
        let Some(end) = index.checked_add(width) else {
            break;
        };
        let Some(part) = input.get(index..end) else {
            break;
        };
        output.extend_from_slice(part);
        index = end;
        count = count.saturating_add(1);
    }
    output
}

/// Возвращает длину следующего UTF-8 scalar value либо одного некорректного octet.
fn next_char_len(input: &[u8]) -> usize {
    let Some(first) = input.first().copied() else {
        return 0;
    };
    let width = match first {
        0x00..=0x7f => 1,
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return 1,
    };
    match input.get(..width) {
        Some(candidate) if std::str::from_utf8(candidate).is_ok() => width,
        _ => 1,
    }
}

/// Отличает зарезервированный namespace syntax от просто некорректной ссылки.
fn valid_namespace(reference: &str) -> bool {
    let mut components = reference.split('.');
    let Some(first) = components.next() else {
        return false;
    };
    if !valid_name(first) {
        return false;
    }
    let mut count = 1_usize;
    for component in components {
        if component.is_empty() || !valid_variable_component(component) {
            return false;
        }
        count = count.saturating_add(1);
    }
    count >= 2
}

/// Проверяет обычный identifier либо decimal match-variable component.
fn valid_variable_component(value: &str) -> bool {
    match value.bytes().all(|byte| byte.is_ascii_digit()) {
        true => !value.is_empty(),
        false => valid_name(value),
    }
}

#[cfg(test)]
#[path = "variables_tests.rs"]
mod tests;
