//! The theme: Tailwind's design tokens as CSS variables (docs/PLAN.md D3).

use std::collections::BTreeMap;

use otf_typeset_tree::Error;

#[cfg(feature = "tailwind")]
use crate::generated::DEFAULT_THEME;

/// The design tokens Tailwind's utilities and [`Base::Tailwind`](crate::Base)
/// read, as Tailwind v4's `@theme` holds them: CSS variables in namespaces. `bg-brand` reads `--color-brand`, `p-4` is 4
/// times `--spacing`, `text-sm` reads `--text-sm` and
/// `--text-sm--line-height`, `md:` reads `--breakpoint-md`.
///
/// `style` objects take plain values and read no tokens.
///
/// [`Theme::new`] has Tailwind's defaults (with the `tailwind` feature). [`Theme::set`] adds or overrides a
/// token, as `@theme { --color-brand: #0f766e; }` does; [`Theme::remove_namespace`]
/// clears one, as `--color-*: initial;` does. Values are plain CSS values
/// (no `var()` or `calc()`), checked when a class uses them.
///
/// ```
/// use otf_typeset_style::Theme;
///
/// let mut theme = Theme::new();
/// theme.set("--color-brand", "#0f766e")?;
/// theme.set("--spacing", "0.2rem")?;
/// assert_eq!(theme.get("--color-brand"), Some("#0f766e"));
/// # Ok::<(), otf_typeset_tree::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    vars: BTreeMap<String, String>,
}

impl Default for Theme {
    fn default() -> Self {
        Self::new()
    }
}

impl Theme {
    /// The default theme. With the `tailwind` feature, Tailwind's, from the
    /// release `TAILWIND_VERSION` names; without it, no tokens.
    pub fn new() -> Self {
        #[cfg(not(feature = "tailwind"))]
        return Self::empty();
        #[cfg(feature = "tailwind")]
        Self {
            vars: DEFAULT_THEME
                .iter()
                .map(|&(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
        }
    }

    /// A theme with no tokens at all.
    pub fn empty() -> Self {
        Self {
            vars: BTreeMap::new(),
        }
    }

    /// A token's value.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.vars.get(name).map(String::as_str)
    }

    /// Adds or overrides a token. Its name is `--` and then lowercase letters,
    /// digits, `-`, `_` and `.`; its value is not empty and holds no `var()`
    /// or `calc()`.
    pub fn set(&mut self, name: impl Into<String>, value: impl Into<String>) -> Result<(), Error> {
        let name = name.into();
        let value = value.into();
        let valid_name = name.len() > 2
            && name.starts_with("--")
            && name.bytes().skip(2).all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.')
            });
        if !valid_name {
            return Err(Error::invalid(format!("theme variable name \"{name}\"")));
        }
        let value = value.trim().to_owned();
        if value.is_empty() {
            return Err(Error::invalid(format!("theme variable {name} is empty")));
        }
        if value.contains("var(") || value.contains("calc(") {
            return Err(Error::unsupported(format!(
                "theme variable {name}: \"{value}\" (theme values are plain CSS values, without var() or calc())"
            )));
        }
        self.vars.insert(name, value);
        Ok(())
    }

    /// Removes a token, giving its value.
    pub fn remove(&mut self, name: &str) -> Option<String> {
        self.vars.remove(name)
    }

    /// Removes every token whose name starts with `prefix` (`--color-`).
    pub fn remove_namespace(&mut self, prefix: &str) {
        self.vars.retain(|name, _| !name.starts_with(prefix));
    }

    /// Every token, by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.vars.iter().map(|(n, v)| (n.as_str(), v.as_str()))
    }

    /// `--{namespace}-{key}`.
    #[cfg(feature = "tailwind")]
    pub(crate) fn lookup(&self, namespace: &str, key: &str) -> Option<&str> {
        self.get(&format!("--{namespace}-{key}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "tailwind")]
    #[test]
    fn defaults_come_from_tailwind() {
        let theme = Theme::new();
        assert_eq!(theme.get("--spacing"), Some("0.25rem"));
        assert_eq!(
            theme.lookup("color", "red-500"),
            Some("oklch(63.7% 0.237 25.331)")
        );
        assert_eq!(theme.get("--text-sm--line-height"), Some("1.428571429"));
        assert!(
            theme
                .get("--default-font-family")
                .is_some_and(|f| f.contains("sans-serif"))
        );
        assert_eq!(Theme::default(), theme);
        assert!(theme.iter().count() > 300);
    }

    #[cfg(feature = "tailwind")]
    #[test]
    fn set_remove_and_namespaces() {
        let mut theme = Theme::new();
        theme.set("--color-brand", " #0f766e ").unwrap();
        assert_eq!(theme.get("--color-brand"), Some("#0f766e"));
        assert_eq!(theme.remove("--color-brand"), Some("#0f766e".into()));
        theme.remove_namespace("--color-");
        assert_eq!(theme.lookup("color", "red-500"), None);
        assert!(theme.get("--spacing").is_some());
        assert_eq!(Theme::empty().iter().count(), 0);
    }

    #[cfg(not(feature = "tailwind"))]
    #[test]
    fn without_tailwind_a_theme_starts_empty_and_still_works() {
        let mut theme = Theme::new();
        assert_eq!(theme, Theme::empty());
        theme.set("--color-brand", "#0f766e").unwrap();
        assert_eq!(theme.get("--color-brand"), Some("#0f766e"));
    }

    #[test]
    fn set_refuses_bad_names_and_values() {
        let mut theme = Theme::new();
        for name in ["color-x", "--", "--Color", "--a b"] {
            assert!(theme.set(name, "red").is_err(), "{name}");
        }
        assert!(theme.set("--color-x", " ").is_err());
        let error = theme.set("--spacing", "calc(1px * 2)").unwrap_err();
        assert_eq!(error.code(), otf_typeset_tree::ErrorCode::Unsupported);
        assert!(theme.set("--color-x", "var(--color-y)").is_err());
    }
}
