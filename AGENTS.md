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

## Studio delivery

- Read the current handoff and working sprint before starting. Keep one owner per file. For parallel work assign independent, bounded questions or modules to the New World technical roles. The lead integrates and checks the package. Consult visual or editing roles only for the relevant review. Use the New World workflow when working on series material.
- Stage director rehearsals with real Java terrain, blocks, items and authorized models. No invented block or display entity substitutes. Historical parser fixtures are compatibility checks only. Preserve old projects.
- Use disposable profiles and copies for QA. Keep one root launcher, an intact rollback and the full package for every active host. Archive only verified idle packages outside releases. Do not silently change a running connector.
- Record evidence in the version handoff and update the current sprint. Keep comments about non-obvious intent, invariants and failure handling. Do not repeat the code in prose. No branch, commit or push without an explicit request.
