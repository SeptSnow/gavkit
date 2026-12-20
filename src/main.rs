mod fetch;
mod version;

use std::io::{self, BufWriter, Write};
use std::num::NonZeroUsize;
use std::process::ExitCode;

use clap::Parser;
use futures::StreamExt;
use futures::stream;

use crate::fetch::{Coordinate, FetchError, Fetcher};
use crate::version::MavenVersion;

const MAX_CONCURRENCY: usize = 16;

#[derive(Debug, Parser)]
#[command(
    name = "gavkit",
    version,
    about = "List Maven artifact versions in GAV format",
    arg_required_else_help = true,
    after_help = "Examples:\n  gavkit org.springframework:spring-core\n  gavkit --latest com.google.guava:guava\n  gavkit -n 5 org.apache.commons:commons-lang3\n  gavkit -n 3 org.slf4j:slf4j-api com.fasterxml.jackson.core:jackson-databind"
)]
struct Cli {
    /// Maven coordinates as groupId:artifactId
    #[arg(value_name = "COORDINATE", required = true)]
    coordinates: Vec<Coordinate>,

    /// Show only the latest version
    #[arg(short, long, conflicts_with = "count")]
    latest: bool,

    /// Show the latest N versions
    #[arg(short = 'n', long, value_name = "N")]
    count: Option<NonZeroUsize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Selection {
    All,
    Latest,
    Top(usize),
}

impl Selection {
    fn from_cli(cli: &Cli) -> Self {
        if cli.latest {
            Self::Latest
        } else if let Some(count) = cli.count {
            Self::Top(count.get())
        } else {
            Self::All
        }
    }

    fn limit(self, total: usize) -> usize {
        match self {
            Self::All => total,
            Self::Latest => 1.min(total),
            Self::Top(count) => count.min(total),
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli).await {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<ExitCode, io::Error> {
    let selection = Selection::from_cli(&cli);
    let fetcher = match Fetcher::new() {
        Ok(fetcher) => fetcher,
        Err(error) => {
            eprintln!("error: {error}");
            return Ok(ExitCode::FAILURE);
        }
    };

    let concurrency = cli.coordinates.len().clamp(1, MAX_CONCURRENCY);
    let results = stream::iter(cli.coordinates.into_iter().map(move |coordinate| {
        let fetcher = fetcher.clone();
        async move { fetch_one(&fetcher, coordinate).await }
    }))
    .buffered(concurrency)
    .collect::<Vec<Result<(Coordinate, Vec<MavenVersion>), FetchError>>>()
    .await;

    let stdout = io::stdout();
    let mut output = BufWriter::new(stdout.lock());
    let mut failed = false;

    for result in results {
        match result {
            Ok((coordinate, mut versions)) => {
                versions.sort_by(|left, right| right.cmp(left));
                let limit = selection.limit(versions.len());
                for version in versions.iter().take(limit) {
                    if let Err(error) = writeln!(output, "{coordinate}:{}", version.as_str()) {
                        if error.kind() == io::ErrorKind::BrokenPipe {
                            return Ok(ExitCode::SUCCESS);
                        }
                        return Err(error);
                    }
                }
            }
            Err(error) => {
                failed = true;
                eprintln!("error: {error}");
            }
        }
    }

    if let Err(error) = output.flush() {
        if error.kind() == io::ErrorKind::BrokenPipe {
            return Ok(ExitCode::SUCCESS);
        }
        return Err(error);
    }

    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

async fn fetch_one(
    fetcher: &Fetcher,
    coordinate: Coordinate,
) -> Result<(Coordinate, Vec<MavenVersion>), FetchError> {
    let versions = fetcher.fetch_versions(&coordinate).await?;
    Ok((coordinate, versions))
}
