# Editor support and registration status

## Local editor support now

This repository includes:

- a project-scoped VS Code file association in `.vscode/settings.json` for `eigenstate/**/*.es` and `eigenstate/**/*.eigenstate`;
- an unpublished VS Code language-support extension in `editors/vscode/`, globally associated only with the unambiguous `.eigenstate` suffix;
- a Sublime Text syntax definition in `editors/sublime/Eigenstate.sublime-syntax`, also associated only with `.eigenstate`.

The short `.es` mapping is deliberately scoped to this repository in VS Code. The other editor definitions avoid globally claiming every `.es` file on a user's machine. VS Code syntax support requires installing the local extension from `editors/vscode`; the project association alone only chooses its language ID.

The grammar covers the current pilot syntax, not the future Eigenstate language. Changes to `.es` syntax must update the sample and both editor grammars together.

For local testing, open `editors/vscode/` as a VS Code extension project and press **F5** to launch an Extension Development Host. For Sublime Text, place `editors/sublime/Eigenstate.sublime-syntax` in the user's `Packages/User` directory; it associates the non-conflicting `.eigenstate` suffix.

## GitHub Linguist: not submitted yet

A Linguist PR is **not ready and has not been opened**. In the upstream `languages.yml`, `.es` is already associated with both Erlang and JavaScript. Adding Eigenstate as another unconditional `.es` claimant would create a three-way classification conflict and could misclassify existing code.

More importantly, Linguist's current [language-extension requirements](https://github.com/github-linguist/linguist/blob/main/CONTRIBUTING.md#language-extension-and-filename-usage-requirements) explicitly reject very new or hobby languages. They require evidence of wide-spread public GitHub usage—normally at least 2,000 indexed files per extension in the last year (or 200 for a filename expected once per repository), with distribution across independent repositories. This project currently has one tiny `.es` example and does not meet that bar. A premature PR would be contrary to their published policy, not useful early registration.

The relevant upstream records are [`languages.yml`](https://github.com/github-linguist/linguist/blob/main/lib/linguist/languages.yml) and the [contribution guide](https://github.com/github-linguist/linguist/blob/main/CONTRIBUTING.md). When Eigenstate has a stable syntax and qualifying independent usage, revisit Linguist with classifier samples and a disambiguation strategy—not just a one-line extension claim.

## Extension strategy

Keep `.es` supported explicitly inside Eigenstate projects, where the intended language is unambiguous. For new files outside controlled workspaces, prefer the longer `.eigenstate` suffix if tooling and user workflows permit it. This preserves the short extension in the project without asking global tooling to confuse it with existing Erlang, JavaScript, or locale files.
