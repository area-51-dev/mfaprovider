# Security policy

mfa-provider keeps the seeds of people's second factors, so reports about its security are welcome and taken seriously.

## Reporting a vulnerability
Please do **not** open a public issue. Use GitHub's private reporting: on the repository's **Security** tab, choose **Report a vulnerability**. Say what you found, how to reproduce it, and which version.

This is a one-person project: expect an answer within a few days, and a fix or a written reason as soon as it can be made. Please give a reasonable time before telling others.

## What is already written down
- [docs/threat-model.md](docs/threat-model.md): assets, attackers, what the code does about them, accepted risks, and the dependency audit exceptions.
- [docs/tasks/open/0013-mvp-security-review-and-release.md](docs/tasks/open/0013-mvp-security-review-and-release.md): the findings of the security reviews, with what is fixed and what is open.
- [docs/release.md](docs/release.md) and [docs/repository-settings.md](docs/repository-settings.md): how releases are built and signed, and how the repository is protected.

## Supported versions
The latest release only, until the project is past 1.0.
