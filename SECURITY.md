# Security policy

## Scope

`litterkeep-server` is a self-hosted mail server that implements its own SMTP,
IMAP, POP3 and ManageSieve protocol handling, its own MIME/Sieve parsing and
its own filesystem store. It is a research-grade implementation with a
documented verification matrix, not a hardened internet-facing product.

The project does not claim full RFC conformance and does not claim
interoperability with any real-world mail client or server beyond the
black-box checks recorded in `docs/acceptance.tsv`.

## Reporting a vulnerability

Report suspected vulnerabilities privately through GitHub Security Advisories
(the "Report a vulnerability" button on the Security tab of the repository).
Please include:

1. the affected component (SMTP, IMAP, POP3, ManageSieve, MIME, Sieve, store);
2. the exact input or command sequence that triggers the problem;
3. the observed effect and the expected one.

Do not open a public issue for a vulnerability before a fix exists.

## Known exposure

The following are known and accepted properties of the current checkpoint, not
undisclosed bugs:

- The server speaks STARTTLS and implicit TLS, but it does not enforce
  certificate trust for incoming sessions by default.
- `init` creates local acceptance accounts with generated passwords in
  `test-accounts.tsv`. This is a test bootstrap; real accounts, domains and
  aliases are managed by the offline `user`, `domain` and `alias` commands
  (see `docs/operations.md`).
- The filesystem store keeps message blobs and journals on disk with a
  `litterkeep-store-v2` marker. There is no automatic migration from earlier
  development formats.
- A fixed outgoing route accepts only an explicit numeric `IP:port`. The MX route
  policy (`serve-all-mail-outbound-mx-starttls`) resolves recipient domains
  through the system resolver in `/etc/resolv.conf` and delivers over
  plaintext SMTP to the MX host on port 25.
- The incoming MX listener (`serve-mx`, `serve-mx-starttls`) offers no `AUTH`
  and no relay; it accepts mail for local recipients only.
- With `hook_socket` configured, the external filter process receives envelope
  fields and, at the DATA end and before an outgoing delivery, the raw message
  body. That socket is a trusted component of the deployment.
- DKIM signing uses a PEM RSA private key named by `server.conf`;
  `must_change_password` accounts are refused until the password is changed.
- Connection admission and failed-login blocks are enforced in the reactor with
  configurable defaults, but they are not a substitute for a host firewall,
  network filtering or an upstream anti-abuse service.
- The runtime control socket is local only: it is created with mode 0600 in the
  service temporary directory, its locator has mode 0600 in the data directory,
  and it exposes lifecycle state and counters only.

## Deployment guidance

The server has native TLS listeners, a connection and failed-login anti-abuse
policy, versioned systemd units with a single capability and local-only metrics;
these were verified on a clean Fedora Linux 44 podman machine with a local CA
(see `docs/operations.md`). It is still a research-grade implementation and is
not claimed to be a hardened internet-facing product. Before any public
exposure: install a CA-issued certificate, open only the required ports and
restrict POPPASSD, deploy monitoring and alerting for the documented metrics and
thresholds, schedule backups with restore drills, harden the host OS, test
autostart across a reboot, and check interoperability with the intended clients.
