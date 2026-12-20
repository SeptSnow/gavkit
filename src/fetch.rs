use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use quick_xml::Reader;
use quick_xml::escape::resolve_xml_entity;
use quick_xml::events::Event;
use reqwest::Client;

use crate::version::MavenVersion;

const REPOSITORY_BASE: &str = "https://repo1.maven.org/maven2";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub struct Coordinate {
    group_id: String,
    artifact_id: String,
}

impl Coordinate {
    pub fn metadata_url(&self) -> String {
        let group_path = self.group_id.replace('.', "/");
        format!(
            "{REPOSITORY_BASE}/{group_path}/{}/maven-metadata.xml",
            self.artifact_id
        )
    }
}

impl fmt::Display for Coordinate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.group_id, self.artifact_id)
    }
}

impl FromStr for Coordinate {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut parts = value.split(':');
        let group_id = parts.next().unwrap_or_default();
        let artifact_id = parts.next().unwrap_or_default();

        if parts.next().is_some() {
            return Err(format!(
                "invalid coordinate `{value}`: expected groupId:artifactId"
            ));
        }

        if group_id.is_empty() || artifact_id.is_empty() {
            return Err(format!(
                "invalid coordinate `{value}`: expected groupId:artifactId"
            ));
        }

        if !group_id.split('.').all(is_valid_group_segment) {
            return Err(format!("invalid groupId in coordinate `{value}`"));
        }

        if !is_valid_artifact(artifact_id) {
            return Err(format!("invalid artifactId in coordinate `{value}`"));
        }

        Ok(Self {
            group_id: group_id.to_owned(),
            artifact_id: artifact_id.to_owned(),
        })
    }
}

fn is_valid_group_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn is_valid_artifact(artifact: &str) -> bool {
    artifact
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

#[derive(Debug)]
pub enum FetchError {
    Client(reqwest::Error),
    Request {
        coordinate: String,
        source: reqwest::Error,
    },
    Status {
        coordinate: String,
        status: u16,
    },
    NotFound {
        coordinate: String,
    },
    Xml {
        coordinate: String,
        source: quick_xml::Error,
    },
    NoVersions {
        coordinate: String,
    },
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Client(source) => write!(f, "failed to build HTTP client: {source}"),
            Self::Request {
                coordinate,
                source,
            } => write!(f, "request failed for {coordinate}: {source}"),
            Self::Status { coordinate, status } => {
                write!(f, "request failed for {coordinate}: HTTP {status}")
            }
            Self::NotFound { coordinate } => {
                write!(f, "artifact not found: {coordinate}")
            }
            Self::Xml { coordinate, source } => {
                write!(f, "invalid metadata for {coordinate}: {source}")
            }
            Self::NoVersions { coordinate } => {
                write!(f, "no versions found for {coordinate}")
            }
        }
    }
}

impl std::error::Error for FetchError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Client(source) | Self::Request { source, .. } => Some(source),
            Self::Xml { source, .. } => Some(source),
            Self::Status { .. } | Self::NotFound { .. } | Self::NoVersions { .. } => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Fetcher {
    client: Client,
}

impl Fetcher {
    pub fn new() -> Result<Self, FetchError> {
        let client = Client::builder()
            .user_agent(concat!("gavkit/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(FetchError::Client)?;

        Ok(Self { client })
    }

    pub async fn fetch_versions(
        &self,
        coordinate: &Coordinate,
    ) -> Result<Vec<MavenVersion>, FetchError> {
        let coordinate_name = coordinate.to_string();
        let url = coordinate.metadata_url();

        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|source| FetchError::Request {
                coordinate: coordinate_name.clone(),
                source,
            })?;

        let status = response.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Err(FetchError::NotFound {
                coordinate: coordinate_name,
            });
        }
        if !status.is_success() {
            return Err(FetchError::Status {
                coordinate: coordinate_name,
                status: status.as_u16(),
            });
        }

        let body = response
            .bytes()
            .await
            .map_err(|source| FetchError::Request {
                coordinate: coordinate_name.clone(),
                source,
            })?;

        let versions = parse_versions(&body).map_err(|source| FetchError::Xml {
            coordinate: coordinate_name.clone(),
            source,
        })?;

        if versions.is_empty() {
            return Err(FetchError::NoVersions {
                coordinate: coordinate_name,
            });
        }

        Ok(versions
            .into_iter()
            .map(MavenVersion::parse)
            .collect::<Vec<_>>())
    }
}

fn parse_versions(xml: &[u8]) -> Result<Vec<String>, quick_xml::Error> {
    let mut reader = Reader::from_reader(xml);
    let mut buffer = Vec::new();
    let mut versions = Vec::new();
    let mut in_versions = false;
    let mut in_version = false;
    let mut current = String::new();

    loop {
        match reader.read_event_into(&mut buffer) {
            Ok(Event::Start(event)) => match event.local_name().as_ref() {
                b"versions" => in_versions = true,
                b"version" if in_versions => {
                    in_version = true;
                    current.clear();
                }
                _ => {}
            },
            Ok(Event::End(event)) => match event.local_name().as_ref() {
                b"versions" => in_versions = false,
                b"version" if in_version => {
                    in_version = false;
                    let value = current.trim();
                    if !value.is_empty() {
                        versions.push(value.to_owned());
                    }
                }
                _ => {}
            },
            Ok(Event::Text(event)) if in_version => {
                current.push_str(&event.decode()?);
            }
            Ok(Event::GeneralRef(event)) if in_version => {
                let reference = event.decode()?;
                match resolve_reference(&reference) {
                    Some(value) => current.push_str(&value),
                    None => {
                        current.push('&');
                        current.push_str(&reference);
                        current.push(';');
                    }
                }
            }
            Ok(Event::CData(event)) if in_version => {
                current.push_str(&String::from_utf8_lossy(event.as_ref()));
            }
            Ok(Event::Eof) => break,
            Err(error) => return Err(error),
            _ => {}
        }
        buffer.clear();
    }

    Ok(versions)
}

fn resolve_reference(reference: &str) -> Option<String> {
    if let Some(numeric) = reference.strip_prefix('#') {
        let code = if let Some(hex) = numeric.strip_prefix('x') {
            u32::from_str_radix(hex, 16).ok()?
        } else {
            numeric.parse::<u32>().ok()?
        };
        return char::from_u32(code).map(|character| character.to_string());
    }

    resolve_xml_entity(reference).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::{Coordinate, parse_versions};
    use std::str::FromStr;

    #[test]
    fn extracts_versions_from_metadata() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
            <metadata>
              <groupId>org.example</groupId>
              <artifactId>demo</artifactId>
              <versioning>
                <latest>2.0</latest>
                <release>2.0</release>
                <versions>
                  <version>1.0</version>
                  <version>1.1</version>
                  <version>2.0</version>
                </versions>
              </versioning>
            </metadata>"#;

        let versions = parse_versions(xml).expect("metadata should parse");
        assert_eq!(versions, vec!["1.0", "1.1", "2.0"]);
    }

    #[test]
    fn decodes_xml_references_in_versions() {
        let xml = br#"<metadata><versioning><versions><version>1.0&#45;RC1</version></versions></versioning></metadata>"#;
        let versions = parse_versions(xml).expect("metadata should parse");
        assert_eq!(versions, vec!["1.0-RC1"]);
    }

    #[test]
    fn builds_metadata_url() {
        let coordinate = Coordinate::from_str("org.apache.commons:commons-lang3").unwrap();
        assert_eq!(
            coordinate.metadata_url(),
            "https://repo1.maven.org/maven2/org/apache/commons/commons-lang3/maven-metadata.xml"
        );
    }

    #[test]
    fn rejects_invalid_coordinates() {
        assert!(Coordinate::from_str("").is_err());
        assert!(Coordinate::from_str("org.example").is_err());
        assert!(Coordinate::from_str("org.example:demo:1.0").is_err());
        assert!(Coordinate::from_str("org..example:demo").is_err());
        assert!(Coordinate::from_str("org.example:../demo").is_err());
    }
}
