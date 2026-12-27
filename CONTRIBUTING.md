# Contributing to ICM Epic

Thank you for your help. ICM Epic follows one rule: **keep it simple**. A change that removes something is often better than a change that adds something.

## Before you start

- For a bug, open an issue with the steps to see it, your system and the app version.
- For a new feature, open an issue first. Say which problem it solves and why the app cannot stay smaller without it.

## Make a change

1. Fork the repo, and make a branch from `dev`.
2. Install the packages with `npm install`.
3. Write a test that fails first, then make it pass. The Rust tests are in each crate, and the frontend tests are in `tests/`.
4. Run all checks.

   ```sh
   npm test && npm run build
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

5. If you change a command between the frontend and Rust, update `docs/API.md` and the browser mock in `src/js/mock/`.
6. Open a pull request to `dev`. Describe what changed and how you tested it.

## Rules for the design

- **Files first.** Data goes in plain files in the epic folder. There is no database.
- **The official CLI only.** Run the `claude` CLI. Never read or send the files in `~/.claude`.
- **The person pushes.** Claude never pushes or opens a PR. The app does it after an approval.
- **No shell.** Start programs with separate arguments, never through a shell string.
- **Calm UI.** Use few words, one icon set (Lucide style) and the color tokens in `src/styles.css`.

## Commit messages

Use one line with a gitmoji, in the imperative mood, for example `✨ Add repo search` or `🐛 Fix a lost note`.

## License

By sending a change, you agree that it uses the [MIT license](LICENSE) of the project.
