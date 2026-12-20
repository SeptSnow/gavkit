use std::cmp::Ordering;

/// Parsed Maven version supporting ordering comparable to Maven's ComparableVersion
#[derive(Debug, Clone)]
pub struct MavenVersion {
    raw: String,
    tokens: Vec<Token>,
}

impl MavenVersion {
    pub fn parse(raw: String) -> Self {
        let tokens = tokenize(&raw);
        Self { raw, tokens }
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }

    pub fn cmp(&self, other: &Self) -> Ordering {
        compare_tokens(&self.tokens, &other.tokens)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Numeric(String),
    Qualifier(Qualifier),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Qualifier {
    Alpha,
    Beta,
    Milestone,
    Rc,
    Snapshot,
    Release,
    Sp,
    Other(String),
}

impl Qualifier {
    fn parse(token: &str) -> Self {
        match token {
            "alpha" | "a" => Self::Alpha,
            "beta" | "b" => Self::Beta,
            "milestone" | "m" => Self::Milestone,
            "rc" | "cr" => Self::Rc,
            "snapshot" => Self::Snapshot,
            "ga" | "final" | "release" | "" => Self::Release,
            "sp" => Self::Sp,
            other => Self::Other(other.to_owned()),
        }
    }

    fn rank(&self) -> u8 {
        match self {
            Self::Alpha => 0,
            Self::Beta => 1,
            Self::Milestone => 2,
            Self::Rc => 3,
            Self::Snapshot => 4,
            Self::Release => 5,
            Self::Sp => 6,
            Self::Other(_) => 7,
        }
    }

    fn cmp(&self, other: &Self) -> Ordering {
        match self.rank().cmp(&other.rank()) {
            Ordering::Equal => match (self, other) {
                (Self::Other(a), Self::Other(b)) => a.cmp(b),
                _ => Ordering::Equal,
            },
            order => order,
        }
    }
}

fn tokenize(version: &str) -> Vec<Token> {
    let lowered = version.to_ascii_lowercase();
    let bytes = lowered.as_bytes();
    let len = bytes.len();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < len {
        let byte = bytes[i];
        if byte.is_ascii_digit() {
            let start = i;
            while i < len && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let digits = &lowered[start..i];
            let trimmed = digits.trim_start_matches('0');
            let normalized = if trimmed.is_empty() { "0" } else { trimmed };
            tokens.push(Token::Numeric(normalized.to_owned()));
        } else if byte.is_ascii_alphabetic() {
            let start = i;
            while i < len && bytes[i].is_ascii_alphabetic() {
                i += 1;
            }
            tokens.push(Token::Qualifier(Qualifier::parse(&lowered[start..i])));
        } else {
            i += 1;
        }
    }

    tokens
}

fn compare_tokens(left: &[Token], right: &[Token]) -> Ordering {
    let mut index = 0;

    loop {
        match (left.get(index), right.get(index)) {
            (None, None) => return Ordering::Equal,
            (Some(l), Some(r)) => match compare_token(l, r) {
                Ordering::Equal => index += 1,
                order => return order,
            },
            (Some(l), None) => match compare_with_missing(l) {
                Ordering::Equal => index += 1,
                order => return order,
            },
            (None, Some(r)) => match compare_with_missing(r).reverse() {
                Ordering::Equal => index += 1,
                order => return order,
            },
        }
    }
}

fn compare_token(left: &Token, right: &Token) -> Ordering {
    match (left, right) {
        (Token::Numeric(l), Token::Numeric(r)) => compare_numeric(l, r),
        (Token::Numeric(_), Token::Qualifier(_)) => Ordering::Greater,
        (Token::Qualifier(_), Token::Numeric(_)) => Ordering::Less,
        (Token::Qualifier(l), Token::Qualifier(r)) => l.cmp(r),
    }
}

/// Compares a token against an implicit neutral token for a missing position
fn compare_with_missing(token: &Token) -> Ordering {
    match token {
        Token::Numeric(value) => {
            if value == "0" {
                Ordering::Equal
            } else {
                Ordering::Greater
            }
        }
        Token::Qualifier(qualifier) => qualifier.cmp(&Qualifier::Release),
    }
}

fn compare_numeric(left: &str, right: &str) -> Ordering {
    left.len().cmp(&right.len()).then_with(|| left.cmp(right))
}

#[cfg(test)]
mod tests {
    use super::MavenVersion;
    use std::cmp::Ordering;

    fn parse(version: &str) -> MavenVersion {
        MavenVersion::parse(version.to_owned())
    }

    #[test]
    fn orders_common_release_chain() {
        let ordered = [
            "1.0-alpha-1",
            "1.0-alpha-2",
            "1.0-beta",
            "1.0-milestone-1",
            "1.0-rc-1",
            "1.0-SNAPSHOT",
            "1.0",
            "1.0-sp",
            "1.0.1",
            "1.1",
            "2.0",
        ];

        for pair in ordered.windows(2) {
            assert_eq!(parse(pair[0]).cmp(&parse(pair[1])), Ordering::Less);
        }
    }

    #[test]
    fn treats_trailing_zeroes_as_equal() {
        assert_eq!(parse("1.0").cmp(&parse("1.0.0")), Ordering::Equal);
        assert_eq!(parse("1").cmp(&parse("1.0")), Ordering::Equal);
    }

    #[test]
    fn resolves_qualifier_aliases() {
        assert_eq!(parse("1.0.0.Final").cmp(&parse("1.0.0")), Ordering::Equal);
        assert_eq!(parse("1.0.0.RELEASE").cmp(&parse("1.0.0")), Ordering::Equal);
        assert_eq!(parse("1.0-cr1").cmp(&parse("1.0-rc1")), Ordering::Equal);
    }

    #[test]
    fn orders_release_build_versions() {
        assert_eq!(
            parse("1.0-alpha-1").cmp(&parse("1.0-alpha")),
            Ordering::Greater
        );
        assert_eq!(parse("1.0").cmp(&parse("1.0-beta")), Ordering::Greater);
    }

    #[test]
    fn orders_arbitrary_precision_numbers() {
        assert_eq!(
            parse("1.999999999999999999999999").cmp(&parse("1.999999999999999999999998")),
            Ordering::Greater
        );
    }
}
