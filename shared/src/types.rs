use anyhow::anyhow;
use nutype::nutype;
use regex::Regex;

lazy_static::lazy_static! {
    static ref ALPHANUMERIC_RE: Regex = Regex::new(r"^[a-zA-Z0-9_ ]+$").unwrap();
    static ref ITEM_NAME_RE: Regex = Regex::new(r"^[a-zA-Z0-9_' -]+$").unwrap();
}

lazy_static::lazy_static! {
    static ref EMAIL_RE: Regex = Regex::new(r#"^[\w\-\.]+@([\w\-]+\.)+[\w\-]{2,4}$"#).unwrap();
}

fn is_alphanumeric(s: &str) -> anyhow::Result<()> {
    if !ALPHANUMERIC_RE.is_match(s) {
        return Err(anyhow!(
            "Only alphanumeric characters and underscores are allowed."
        ));
    }

    Ok(())
}

fn is_item_name(s: &str) -> anyhow::Result<()> {
    if !ITEM_NAME_RE.is_match(s) {
        return Err(anyhow!(
            "Only alphanumeric characters, spaces, underscores, apostrophes, and hyphens are allowed."
        ));
    }

    Ok(())
}

fn has_no_whitespace(s: &str) -> anyhow::Result<()> {
    if s.contains(" ") {
        return Err(anyhow!("Whitespace is not allowed."));
    }

    Ok(())
}

fn is_not_too_long(s: &str, max_length: usize) -> anyhow::Result<()> {
    if s.chars().count() > max_length {
        return Err(anyhow!(
            "Too long, maximum length is {max_length} characters."
        ));
    }

    Ok(())
}

fn is_not_empty(s: &str) -> anyhow::Result<()> {
    if s.is_empty() {
        return Err(anyhow!("Cannot be empty."));
    }

    Ok(())
}

fn is_email(s: &str) -> anyhow::Result<()> {
    if s.chars().count() <= 254 && EMAIL_RE.is_match(s) {
        Ok(())
    } else {
        Err(anyhow!("Invalid email."))
    }
}

fn validate_username(s: &str) -> anyhow::Result<()> {
    is_not_empty(s)?;
    has_no_whitespace(s)?;
    is_not_too_long(s, 20)?;
    is_alphanumeric(s)?;

    Ok(())
}

#[nutype(
    sanitize(trim),
    validate(with = validate_username, error = anyhow::Error),
    derive(Deserialize, Serialize, Debug, PartialEq, Clone, Deref, FromStr)
)]
pub struct Username(String);

#[nutype(
    sanitize(trim, lowercase),
    validate(with = is_email, error = anyhow::Error),
    derive(Deserialize, Serialize, Debug, PartialEq, Clone, Deref)
)]
pub struct Email(String);

#[nutype(
    sanitize(trim),
    validate(len_char_min = 5, len_char_max = 128),
    derive(Deserialize, Serialize, Debug, PartialEq, Clone, Deref)
)]
pub struct Password(String);

// #[nutype(
//     sanitize(trim),
//     validate(len_char_max = 32, regex = ALPHANUMERIC_RE),
//     derive(Deserialize, Serialize, Debug, PartialEq, Clone, Deref)
// )]
// pub struct AssetName(String);

#[nutype(
    sanitize(with=|v| v.round()),
    validate(greater_or_equal = 0.0, less = 1000000000.0),
    default=0.0,
    derive(Deserialize, Serialize, Debug, PartialEq, Clone, Copy, Deref, Default)
)]
pub struct ItemPrice(f64);

fn validate_item_name(s: &str) -> anyhow::Result<()> {
    is_not_empty(s)?;
    is_not_too_long(s, 100)?;
    is_item_name(s)?;

    Ok(())
}

#[nutype(
    sanitize(trim),
    validate(with = validate_item_name, error = anyhow::Error),
    derive(Deserialize, Serialize, Debug, PartialEq, Eq, Hash, Clone, Deref)
)]
pub struct ItemName(String);

#[nutype(
    validate(greater_or_equal = 1, less = 100),
    derive(Deserialize, Serialize, Debug, PartialEq, Clone, Copy, Deref, Default),
    default = 20
)]
pub struct PaginationLimit(i64);

#[nutype(
    validate(not_empty, len_char_max = 200),
    derive(Deserialize, Serialize, Debug, PartialEq, Clone, Deref)
)]
pub struct ChatContent(String);

#[nutype(
    validate(greater_or_equal = 0, less = 1000),
    default = 0,
    derive(
        Deserialize,
        Serialize,
        Debug,
        PartialEq,
        Eq,
        PartialOrd,
        Ord,
        Clone,
        Copy,
        Deref,
        Display,
        Default,
        Into,
        TryFrom
    )
)]
pub struct UpgradeLevel(u64);

impl UpgradeLevel {
    pub fn checked_add(self, amount: u64) -> Option<Self> {
        self.into_inner()
            .checked_add(amount)
            .and_then(|level| Self::try_new(level).ok())
    }

    pub fn saturating_sub(self, amount: u64) -> Self {
        Self::try_new(self.into_inner().saturating_sub(amount))
            .expect("saturating subtraction must produce a valid upgrade level")
    }
}
