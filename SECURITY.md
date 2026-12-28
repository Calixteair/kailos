# Security policy

## Supported versions
kailOS is pre-release. Only the `main` branch is supported; there is no released version yet.

## Reporting a vulnerability
Report privately through GitHub: open the **Security** tab of the repository and choose **Report a vulnerability** (private vulnerability reporting). **Never open a public issue** for a vulnerability.

Please include:
- what is affected (component, file, version or commit);
- the steps to reproduce, or a proof of concept;
- the impact as you understand it;
- any fix or mitigation you propose.

kailOS is a volunteer project: replies are best effort, with no guaranteed delay. Reports are acknowledged and fixed as soon as the maintainer can.

## Scope
In scope: the installer, the pacman packages and repository, the signing keys and the release process, `kailosd`, and the CI workflows.

Out of scope: vulnerabilities in upstream software (Arch Linux, Hyprland, other packages): report them upstream.

## Release signing key
kailOS packages are signed. The release key fingerprint is:

```
85E5 DDC2 2235 A81A 3DBE  97E7 0B68 2A3E C8A0 207F
```

How the key is created, renewed and revoked: [`docs/process/release-key.md`](docs/process/release-key.md).
