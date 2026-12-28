# Code signing policy

DPSPULSE is an open-source Windows application maintained by Nischhal Raj Subba.
Windows release binaries are built from this public repository by the
`Windows DPSPULSE.exe (MSVC)` GitHub Actions workflow on GitHub-hosted runners.

## Signing

- Code signing for Windows releases is provided through the SignPath
  Foundation free open-source program, subject to approval and configuration.
- Only artifacts produced by this repository's GitHub Actions workflow are
  submitted for signing. Locally built or third-party binaries are never signed
  under this policy.
- The maintainer reviews and approves each signing request before a signed
  binary is published.
- Signing credentials and API tokens are never committed to this repository.
  The workflow reads the SignPath API token from the GitHub Actions secret
  `SIGNPATH_API_TOKEN`.
- Signing is enabled only when the repository variables
  `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, and
  `SIGNPATH_SIGNING_POLICY_SLUG` are set. The optional
  `SIGNPATH_ARTIFACT_CONFIGURATION_SLUG` variable defaults to `windows-exe`.
  Until then, builds remain unsigned and Windows SmartScreen may warn that the
  publisher is unknown.

## Verification

After downloading a release, users can verify the executable in Windows via
**Properties → Digital Signatures**, and compare the release asset checksum
published with the GitHub release when available.

## Roles

- Maintainer / release approver: Nischhal Raj Subba
- Contributors may propose changes by pull request, but only the maintainer
  approves releases and signing requests.

## Privacy

DPSPULSE parses combat logs locally. Signing does not change that behavior and
does not send combat-log contents to SignPath; only the built executable
artifact is submitted for signing.
