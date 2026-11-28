# Security policy

## Supported versions

Security fixes go into the latest release. Please upgrade before reporting.

## Reporting a vulnerability

Please **do not open a public issue** for security problems. Report them privately through GitHub's
[private vulnerability reporting](https://github.com/KaijuKiller/bot_killer/security/advisories/new) instead.

Include the bot_killer version (`bot_killer --version`), your OS, and steps to reproduce. You should get a reply
within a week. Once a fix is released, the advisory is published with credit to you, unless you'd rather stay
anonymous.

## Scope

bot_killer reads model files on your disk and, only when remote pulling is enabled, talks to `huggingface.co`, its
download CDN, `ollama.com` and your local Ollama daemon. Issues in those services themselves should go to their
owners. Issues in how bot_killer handles their responses, your Hugging Face token, or files it downloads are in
scope.
