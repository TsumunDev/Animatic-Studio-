# Geonexis

## Repository language

- Write Git commit subjects and bodies, pull requests, issues, release notes,
  changelogs, READMEs and project documentation in English. Use conventional
  commit prefixes. Write new code comments in English.
- Preserve published commit IDs. Record English translations of historical
  messages in `docs/CHANGELOG.md` without rewriting public history.
- Keep localized strings and exact UI labels in their original language.
  Explain them in English. Preserve identifiers, paths, commands, test data
  and verbatim diagnostics.

## Development

- Work only in Geonexis. Treat other projects, including Chronogenesis and
  CocoNation, their source files and their saves as read-only.
- Use stable Rust, deterministic output, bounded resource use and read-only
  world access. Explain the purpose and license of any new dependency.
- Do not claim that the cube proxy matches Minecraft rendering.
- After code changes, run Cargo formatting, checks, Clippy, tests and a
  release build. Document the dataset and command behind each measurement.
  For documentation-only changes, check links and review the diff.
- Never push worlds, licensed assets or private data. Rattle remains an
  independent proof of concept and must not become a dependency.
