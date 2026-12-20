# gavkit

A command-line tool for listing Maven artifact versions, reading `maven-metadata.xml` from Maven Central and printing coordinates in `groupId:artifactId:version` form in descending version order

## Features

- List all versions of an artifact
- Show only the latest version with `--latest`
- Show the latest N versions with `-n/--count`
- Query multiple `groupId:artifactId` coordinates in one invocation
- Sort by Maven version semantics, handling qualifiers such as `alpha`, `beta`, `rc`, `SNAPSHOT` and `sp`
- Fetch multiple coordinates concurrently while preserving argument order in the output

## Install

The install script supports Linux x86_64 and installs `gavkit` to `/usr/local/bin`, using `sudo` when required

Install the latest release:

```sh
curl -fsSL https://raw.githubusercontent.com/SeptSnow/gavkit/refs/heads/master/install.sh | sh
```

Install a specific version:

```sh
curl -fsSL https://raw.githubusercontent.com/SeptSnow/gavkit/refs/heads/master/install.sh | sh -s -- v0.1.0
```

Uninstall:

```sh
curl -fsSL https://raw.githubusercontent.com/SeptSnow/gavkit/refs/heads/master/uninstall.sh | sh
```

## Build

```sh
cargo build --release
```

The executable is written to `target/release/gavkit`, or install it locally:

```sh
cargo install --path .
```

## Usage

```text
Usage: gavkit [OPTIONS] <COORDINATE>...

Arguments:
  <COORDINATE>...  Maven coordinates as groupId:artifactId

Options:
  -l, --latest     Show only the latest version
  -n, --count <N>  Show the latest N versions
  -h, --help       Print help
  -V, --version    Print version
```

Running `gavkit` without arguments prints the help message

## Examples

List all versions:

```sh
gavkit org.springframework:spring-core
```

Show only the latest version:

```sh
gavkit --latest com.google.guava:guava
```

Show the latest 5 versions:

```sh
gavkit -n 5 org.apache.commons:commons-lang3
```

Query multiple artifacts:

```sh
gavkit -n 3 org.slf4j:slf4j-api com.fasterxml.jackson.core:jackson-databind
```

Sample output:

```text
org.apache.commons:commons-lang3:3.22.0
org.apache.commons:commons-lang3:3.21.0
org.apache.commons:commons-lang3:3.20.0
org.apache.commons:commons-lang3:3.19.0
org.apache.commons:commons-lang3:3.18.0
```

## Error Handling

Coordinates that fail to resolve, including artifacts that return HTTP 404, report an error to standard error while the remaining coordinates are still processed, and the process exits with a non-zero status code
