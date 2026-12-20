# Sieve and ManageSieve

> **About this document.** Sieve and ManageSieve profile: advertised capability, RFC 5229 and RFC 5228, acceptance by independent peers.
>
> Documentation navigation - [docs/README.md](README.md), project status - [STATUS.md](../STATUS.md).

## Contents

- [Server profile and advertised extensions](#server-profile-and-advertised-extensions)
- [ManageSieve authentication: PLAIN and SCRAM](#managesieve-authentication-plain-and-scram)
- [Literal framing and TLS negotiation](#literal-framing-and-tls-negotiation)
- [Script catalog management: SETACTIVE, DELETESCRIPT, RENAMESCRIPT](#script-catalog-management-setactive-deletescript-renamescript)
- [Command syntax, string values and script names](#command-syntax-string-values-and-script-names)
- [Catalog quotas and execution error handling](#catalog-quotas-and-execution-error-handling)
- [RFC 3894 copy and repeated fileinto](#rfc-3894-copy-and-repeated-fileinto)
- [RFC 5230 vacation action and the remaining RFC gaps](sieve-vacation.md) - a separate document with its own profile and table of contents

### Server profile and advertised extensions

There is a bounded parser/executor for the mandatory profile, fileinto, redirect,
keep/discard, header/address/size tests and diagnostics. ManageSieve supports
STARTTLS, SASL PLAIN, SCRAM-SHA-1 and SCRAM-SHA-256, literals, CHECKSCRIPT, PUTSCRIPT, LISTSCRIPTS, GETSCRIPT,
SETACTIVE, DELETESCRIPT and RENAMESCRIPT.

The vetted list of advertised extensions and the selected gaps of the modern RFCs
are consolidated in a [separate inventory](sieve-extension-audit.md); the capability
does not advertise unsupported actions/tests.

### ManageSieve authentication: PLAIN and SCRAM

The RFC 5804 §2.1 string initial-response for AUTHENTICATE PLAIN is now accepted
also in bounded client-to-server literal form. The literal passes through the same
TLS-before-auth policy; an independent Linux check before TLS confirms the
argument parsing with a `NO "encryption required"` response, but does not check the password.
SCRAM-SHA-1 is wired to the TLS-only capability and ManageSieve AUTHENTICATE.
An independent Python TLS peer verifies the client proof, the server signature, the rejection
of an incorrect proof and a subsequent NOOP. Litterkeep app interoperability and the STARTTLS
SCRAM wire acceptance were not tested.

The RFC 5804 §2.1 challenge/response flow for PLAIN is supported as well: the absence of
an initial-response leads to an empty quoted challenge; the response may be a quoted
string or a bounded client literal, and `*` cancels the exchange. T262 verified the
non-synchronizing literal response with an independent Linux STARTTLS peer. T275 separately
verified the synchronizing literal after the challenge: the client received the mandatory
continuation before sending the payload and then successfully authenticated Bob. A repeated
login after a cancellation was verified as well. Full ManageSieve SASL compliance is still
not reached. T327 added typed bounded-worker access to the verifier through the
single owner of Accounts.
The native SHA-1/HMAC-SHA-1/PBKDF2 modules are now wired into the SCRAM StoredKey and
ServerKey derivation. The full example of RFC 5802 §5.1 confirms the client proof and
the server signature, and the iteration/salt bounds are limited to a single expensive KDF call.
An Argon2 verifier by itself is not a SCRAM verifier. SASLprep,
the Argon2 `.phc2` account storage and the safe legacy `.phc` migration are implemented;
T317 confirms the legacy transition with an independent SMTP TLS client, but that is not
a ManageSieve SASL verification. T319 added crypto primitive checks of the SCRAM proof and
of the server signature computation. T320 added a versioned randomly salted sidecar for
new accounts and strict verifier loading. T321 backfills the sidecar for
an existing `.phc2` only after a successful password login; the legacy `.phc`
migration also publishes a SCRAM sidecar. T322 added a bounded syntax parser;
T323 fixed its ASCII-only value restriction according to RFC 5802 §7 and added a
typed client-first parser with `n,,`, the SASLprep username, the nonce and optional
extensions. Server-first/client-final/server-final semantic parsing and the SCRAM
state machine are wired in T328. T324 added a server-first builder, T325
a client-final verifier, and T326 a typed server-final message. T328 wired the
ManageSieve session/reactor and verified the SHA-1 exchange with an independent TLS peer;
at the T328 checkpoint SHA-256/PLUS were not yet implemented. The details of the current state
are recorded in the [dependency ledger](dependencies.md).

The current profile advertises SCRAM-SHA-256 and, when a TLS 1.3 exporter is available,
SCRAM-SHA-256-PLUS; both use a separate SHA-256 verifier sidecar and an Accounts owner worker.
Independent Linux peers over implicit TLS and STARTTLS compare the server signature,
an incorrect proof, UNAUTHENTICATE and a repeated session run; the STARTTLS path also
verifies the empty SASL list before the upgrade and the capability after it. This is not a Litterkeep
app check. A separate Rustls peer verifies PLUS over a live implicit-TLS
socket and compares the server signature; the proof is computed with the shared
SHA/HMAC/PBKDF2 helpers of the project, so the cryptographic implementation is not independent. The TLS 1.3 `tls-exporter` is verified
between rustls endpoints and is used by ManageSieve only after a completed
TLS 1.3 handshake.

### Literal framing and TLS negotiation

For client-to-server literals the receiver first reads exactly the declared number of
octets, then the mandatory CRLF terminating the command line; only after that does it
start parsing the next pipelined command. This matches the framing of RFC 5804
§§1.1 and 4. A final string argument is not considered complete right after the
payload. An independent Linux STARTTLS wire test confirmed the expectation of the
delimiter and the preservation of the next command; the integration with the Litterkeep client was not
verified by this test. See [RFC 5804](https://www.rfc-editor.org/rfc/rfc5804.html).

The ManageSieve TLS negotiation follows RFC 5804 §§1.7, 2.2: before STARTTLS the
server advertises an empty SASL mechanism list, then after TLS it reissues the
capability block with SASL PLAIN and without STARTTLS. The same refreshed block
is sent after a successful AUTHENTICATE and includes the authenticated OWNER;
an explicit CAPABILITY preserves OWNER. A repeated STARTTLS is rejected in both
authenticated and unauthenticated encrypted sessions. An independent Linux
socket acceptance verifies the greeting, the explicit CAPABILITY, the TLS transition,
the PLAIN authentication and the post-auth transition. The implicit-TLS greeting is
unit-tested; a separate implicit-TLS network acceptance and the Litterkeep client
interoperability remain unverified. The capability generation always returns
`VERSION "1.0"` with `IMPLEMENTATION` and `SIEVE`, as required for a server
implementing this RFC version; unit and Linux socket tests check the greeting
and the common post-transition capability path. The recommended RFC 5804
`UNAUTHENTICATE` extension is advertised in all states. Its command resets the
ManageSieve FSM and the separate authenticated-account owner of the reactor, keeps
TLS active, and returns the refreshed capabilities without OWNER. Unit tests
and the independent TLS socket acceptance verify the command denial after the
transition and the successful reauthentication on the same TLS session.
The RFC 5804 §2.13 NOOP is accepted before
authentication; an optional quoted tag is returned in the required `(TAG
"...")` response code with quoted-string escaping. Unit tests and the
independent `tests/blackbox/managesieve_noop_tag.py` Linux socket acceptance
verify the untagged/tagged NOOP, the escaping and LOGOUT. The NOOP literal tags are
supported in the synchronizing and non-synchronizing forms, while the other command
literal arguments remain unverified. The RFC 5804 §2.1 mechanisms PLAIN and
SCRAM-SHA-1 are advertised after TLS. T328 independently verified the SCRAM
client proof, the server signature, the invalid-proof response and the subsequent NOOP
recovery over implicit TLS. STARTTLS SCRAM and the Litterkeep app interoperability
remain unverified.

### Script catalog management: SETACTIVE, DELETESCRIPT, RENAMESCRIPT

The RFC 5804 §2.8 requires `SETACTIVE` to carry an `active-sieve-name`; the empty
string disables the active filtering. The parser now rejects a missing argument and
maps `""` to the `None` deactivation value of the store, while non-empty script names
remain unchanged. Parser tests cover missing, empty, ordinary and extra
arguments; the independent NOOP wire scenario also asserts that a missing
`SETACTIVE` is rejected as a syntax error. RFC 5804 §2.8 additionally says
that disabling with an empty string while no script is active is not an error, and
recommends `NONEXISTENT` for an unknown script. The missing-script errors of the Store now
retain a typed cause; ManageSieve returns `NO (NONEXISTENT)` without changing
the original `NotFound` kind used internally. The independent Linux TLS acceptance
`tests/blackbox/managesieve_setactive.py` verifies the empty deactivation before
the activation, the unknown-name rejection, the activation in LISTSCRIPTS, the deactivation of
that active script, the idempotent empty deactivation and the deletion after the disable.
This checks the server and the Store owner, not the Litterkeep app interoperability.

The RFC 5804 §2.10 forbids deleting the active script and recommends the `ACTIVE`
response code. The Store now carries a typed active-script failure to the
ManageSieve completion layer, which replies `NO (ACTIVE)` without mutating the
catalog. The same independent TLS scenario attempts DELETESCRIPT while the
script is active, confirms the error and the unchanged ACTIVE listing, then
deactivates and successfully deletes it. This is server/store wire coverage,
not the Litterkeep app interoperability.

The RFC 5804 §2.11 recommends `ALREADYEXISTS` when RENAMESCRIPT targets an
existing script and permits renaming the active script while keeping it active
under its new name. The typed Store collision errors now produce
`NO (ALREADYEXISTS)`; the Store reopen coverage verifies the collision atomicity and the
durable active-name transfer. The independent Linux TLS acceptance
`tests/blackbox/managesieve_rename.py` verifies the exact collision response,
both original scripts after the rejection, then activates and renames one script
and confirms its bytes and the ACTIVE projection. This is not the Litterkeep app
interoperability.

### Command syntax, string values and script names

The ManageSieve command tokenization now rejects malformed quoted strings instead
of silently dropping an invalid suffix: unterminated strings and unsupported
backslash escapes become syntax errors. The parser regression and the independent
Linux wire acceptance in `tests/blackbox/managesieve_noop_tag.py` verify both
forms while retaining the valid NOOP tag behavior. T328 has since implemented and
independently wire-tested the required SCRAM-SHA-1 mechanism. SCRAM-SHA-256/PLUS,
the STARTTLS SCRAM acceptance and the Litterkeep app interoperability remain open.

The RFC 5804 §1.2 and §4 define the command string values as quoted or literal. The
optional tag of NOOP accepts the bounded sync and non-sync literal-c2s forms;
the independent Linux wire acceptance checks the continuation exchange, the direct
non-sync payload, the exact TAG echoes and the pipeline preservation. GETSCRIPT,
DELETESCRIPT and SETACTIVE also accept final sync/non-sync literal-c2s values.
The zero-octet SETACTIVE literal maps to the same disable state as a quoted
empty string. The Linux unit and wire checks cover the command conversion and the framing.
PUTSCRIPT accepts a literal script name followed by a quoted or literal source;
both synchronization modes are covered by the Linux unit tests and the independent
wire coverage exercises a sync name plus a quoted source and a non-sync name plus a
non-sync source with a pipelined NOOP. An additional independent TLS acceptance
uses a non-sync literal name plus a sync source, then performs a successful
RENAMESCRIPT with two non-sync literal names and activates the result. After a
server restart against the same Store, LISTSCRIPTS preserves the renamed ACTIVE
entry and GETSCRIPT returns the byte-identical source. This proves the tested
literal mutation and persistence paths, not every command string position or the
Litterkeep application interoperability. The RENAMESCRIPT receiver unit tests also
cover the mixed forms, the empty quoted old name and the pipeline preservation.
HAVESPACE accepts a literal name plus one strict decimal size; the independent wire
coverage confirms the parser/state handling before the authentication and the pipeline
preservation, not the authenticated quota response. The RFC 5804 §2.1 declares both
the AUTHENTICATE mechanism and the optional initial response as strings, so either may
use the quoted or literal framing. The receiver now accepts a quoted or sync/non-sync
literal PLAIN mechanism followed by no response, a quoted response, or a
sync/non-sync literal response. It consumes the complete command before
returning the typed unsupported-mechanism result, preserving a pipelined NOOP.
The Linux unit coverage exercises a synchronizing mechanism, and the independent TLS
wire acceptance now separately checks the synchronizing literal mechanism and
response: the server sends a continuation after each marker, then authenticates
Bob. The same peer rejects a literal CRAM response and successfully executes
the following NOOP. The previous non-synchronizing literal/literal combination
also passed the independent wire acceptance.
The other command string positions not listed above remain unverified or unsupported.

The RFC 5804 §1.6 ManageSieve script names now reject the C0/C1 controls, U+2028/U+2029,
a leading BOM and the Unicode 17.0.0 unassigned scalars. The server accepts the
required 128 Unicode-character boundary (up to 512 UTF-8 octets) and does not
impose a filesystem-style slash restriction. `LISTSCRIPTS` emits the names as
quoted strings with the quote and the backslash escaped, so a stored name cannot forge
another response line. The Rust unit checks and an independent STARTTLS client
verify the Unicode/special-character round-trip, the CRLF/control rejection, the
128/129 boundary and the exact listing bytes. This does not claim that the complete
Net-Unicode NFC is now applied to the stored and transmitted script names. The incoming
decomposed names remain accepted and resolve through their NFC alias. The legacy
catalogs are normalized in memory; the canonical-name collisions fail closed rather
than silently dropping a script. The RFC 5198 private-use guidance remains
outstanding, as does the Litterkeep app interoperability.
See [RFC 5804 §1.6](https://www.rfc-editor.org/rfc/rfc5804.html#section-1.6)
and [RFC 5198 §2](https://www.rfc-editor.org/rfc/rfc5198.html#section-2).

### Catalog quotas and execution error handling

The ManageSieve script count, the per-script byte size and the serialized account catalog
are bounded in the Store. The RFC 5804 §1.5 requires a `NO` response containing
the `QUOTA` response code when an imposed quota rejects a command. The Store quota
failures now retain a typed source marker across the owner boundary, and the
mutation completion maps only that marker to `NO (QUOTA)`; even a filesystem
`StorageFull` error retains the generic failure response. The Store tests exercise the
script-count boundary and the reactor response tests distinguish the quota from the disk
errors. The independent Linux TLS acceptance
`tests/blackbox/managesieve_quota.py` uploaded 16 scripts, checked that the
17th receives the exact `NO (QUOTA) "quota exceeded"`, and verified that LISTSCRIPTS
still returns exactly the original 16. This does not verify the Litterkeep client
interoperability.

On a runtime error the partial delivery plan is discarded atomically and only
the implicit keep is applied; the committed diagnostic stores the account, the script version,
the transaction ID and the error type. The offline command `sieve-errors <data-dir>
<account>` prints TSV with a column `outcome=implicit-keep-only`, explicitly reflecting
the absence of partially applied Sieve actions. The Store regression verifies the
durable diagnostic and the fallback after a reopen; the CLI unit regression
verifies the report line. An independent network scenario confirms the implicit
keep on the redirect-limit and the redirect-loop; after stopping the server the command
was run against the same persistent store and confirmed both committed CLI lines.
The server now publishes the effective limit `MAXREDIRECTS "16"` in every
ManageSieve capability block. The capability and the executor use a single
`MAX_REDIRECTS_PER_EVALUATION`; the unit boundary test confirms 16 successful
actions and the rejection on the 17th.

### RFC 3894 copy and repeated fileinto

The RFC 3894 `copy` is implemented for `fileinto` and `redirect`; the script must explicitly
declare `require "copy"`, and `fileinto` additionally requires `fileinto`.
`fileinto :copy` and `redirect :copy` add an action without cancelling the implicit
keep. The unit tests verify the capability gating and the interaction with a subsequent
`discard`. The independent ManageSieve -> SMTP -> IMAP acceptance verifies
`fileinto :copy`: the full RFC822 bytes in INBOX and `Invoices` match. The new
`tests/blackbox/sieve_redirect_copy_peer.py` activates `redirect :copy` through
ManageSieve, verifies the original local copy through Bob IMAP, stops the
single Store owner and drains the durable job to an independent SMTP peer.
The peer envelope, the exact RFC822 bytes, the MIME attachment and its decoded octets
match the local copy. An independent test peer was verified, not Litterkeep
or an arbitrary third-party MTA. The rule was checked against the RFC 3894 §3.

A repeated `fileinto` into the same folder is not an error and does not create a second
instance of the message according to the RFC 5228 §2.10.3. The Store-level regression verifies
the preservation of the single reference after a restart; the independent ManageSieve -> SMTP
-> IMAP acceptance executes two identical `fileinto :copy`, reads both
folders and compares the exact RFC822 bytes.

---

[Documentation navigation](README.md) · [Project status](../STATUS.md) · [README](../README.md)
