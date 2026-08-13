//! Types which make accidental serialization and debug disclosure difficult.

use std::fmt;
use zeroize::Zeroizing;

/// A value which was safe to read from a non-protected accessibility node.
#[derive(Clone, PartialEq, Eq)]
pub struct PublicValue(String);

impl PublicValue {
    /// Bound a public value by UTF-8 bytes without splitting a code point.
    #[must_use]
    pub fn bounded(value: &str, max_bytes: usize) -> Self {
        let end = value
            .char_indices()
            .map(|(index, _)| index)
            .take_while(|index| *index <= max_bytes)
            .last()
            .unwrap_or(0);
        let end = if value.len() <= max_bytes {
            value.len()
        } else {
            end
        };
        Self(value[..end].to_owned())
    }

    /// Borrow the bounded public value.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for PublicValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("PublicValue").field(&self.0).finish()
    }
}

/// Side-effect input which is zeroized on drop and always redacted in diagnostics.
pub struct SensitiveText(Zeroizing<String>);

impl SensitiveText {
    /// Wrap sensitive input in zeroizing storage.
    #[must_use]
    pub fn new(value: String) -> Self {
        Self(Zeroizing::new(value))
    }

    /// Expose the value only at the provider call boundary.
    pub fn expose_to<T>(&self, call: impl FnOnce(&str) -> T) -> T {
        call(&self.0)
    }
}

impl fmt::Debug for SensitiveText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SensitiveText([REDACTED])")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensitive_debug_never_contains_payload_or_length() {
        let value = SensitiveText::new("sentinel-secret-123".into());
        assert_eq!(format!("{value:?}"), "SensitiveText([REDACTED])");
    }

    #[test]
    fn public_value_truncates_on_utf8_boundary() {
        assert_eq!(PublicValue::bounded("a😀b", 4).as_str(), "a");
        assert_eq!(PublicValue::bounded("a😀b", 5).as_str(), "a😀");
    }
}
