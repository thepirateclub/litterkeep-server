# Inventory of modern Sieve extensions

> **About this document.** Inventory of modern Sieve extensions: what is advertised, what is implemented inside, what is not started.
>
> Documentation navigation - [docs/README.md](README.md), project status - [STATUS.md](../STATUS.md).

## Contents

- [Scope of the inventory and the advertised capability](#scope-of-the-inventory-and-the-advertised-capability)
- [Status of the extensions and the next necessary boundaries](#status-of-the-extensions-and-the-next-necessary-boundaries)
- [Server position and implementation history](#server-position-and-implementation-history)
- [RFC 5229 Variables: byte-exact profile](#rfc-5229-variables-byte-exact-profile)
- [RFC 5228 encoded-character: byte-exact profile](#rfc-5228-encoded-character-byte-exact-profile)
- [RFC 5173 body: bounded profile](#rfc-5173-body-bounded-profile)
- [RFC 5429 reject and ereject: protocol refusal profile](#rfc-5429-reject-and-ereject-protocol-refusal-profile)
- [RFC 9042 mailboxid: stable server OBJECTID profile](#rfc-9042-mailboxid-stable-server-objectid-profile)
- [Historical record T421-T429](#historical-record-t421-t429)
- [Evolution of VariableStore and matcher backtracking](#evolution-of-variablestore-and-matcher-backtracking)
- [Base RFC 5228: address lists](#base-rfc-5228-address-lists)

### Scope of the inventory and the advertised capability

Reconciliation date: 2026-09-29. The inventory is limited to the extensions that noticeably change
the compatibility with the modern Sieve clients. It is not a complete list of the
IANA registry and does not replace the separate acceptance for each extension.

The real `SIEVE` capability from `src/managesieve/session.rs`:
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata special-use variables encoded-character body reject ereject mailboxid`.
A unit test of the capability confirms exactly this list. An extension is
considered supported only when it is advertised and has a parser,
the validation, the typed execution semantics and the profile tests.

Decision of 2026-12-20 (T471): after the byte-exact RFC 5229 profile and the
octet AST/runtime boundaries replaced the textual `VariableStore`, both
`variables` and `encoded-character` are advertised. The remaining boundary is a
live ManageSieve wire run with raw octets and a third-party client; the
advertisement does not claim those.

Decision of 2026-12-20 (T472): `body` is advertised after the bounded RFC 5173
profile was added with `:raw`, `:content` and `:text`, MIME-aware part
traversal, no match captures and per-execution scan and glob work budgets. The
remaining boundary is a live ManageSieve wire run with a body script, a
third-party client and a formal conformance corpus; the advertisement does not
claim those.

Decision of 2026-12-20 (T473): `reject` and `ereject` are advertised after the
bounded RFC 5429 profile was added with protocol-level SMTP refusals, multiline
reasons and failure DSN fallback. The remaining boundary is a live ManageSieve
wire run with reject or ereject scripts, a third-party client and delivery to
real recipients; the advertisement does not claim those.

Decision of 2026-12-20 (T474): `mailboxid` is advertised after the bounded RFC
9042 profile was added with a server-generated RFC 8474 MAILBOXID, `fileinto
:mailboxid` with positional fallback and the `mailboxidexists` test. The
remaining boundary is IMAP OBJECTID and its client retrieval, a live ManageSieve
wire run and a third-party client; the advertisement does not claim those.

### Status of the extensions and the next necessary boundaries

| Capability | RFC | Status in litterkeep | Next necessary boundary |
|---|---|---|---|
| `fileinto` | RFC 5228 | Implemented, advertised | The `:create` scenarios are covered by the advertised `mailbox` capability; the modern mailbox selectors remain outside the basic support. |
| `subaddress` | RFC 3598 | Implemented, advertised | Check all the admissible recipient-part variants and the inter-client address conventions. |
| `copy` | RFC 3894 | Implemented, advertised | Check the combinations with the actions and the delivery on an independent profile. |
| `vacation-seconds` | RFC 6131 | Implemented, advertised | The remaining vacation boundaries and the interaction with the extensions require a separate profile. |
| `variables` | [RFC 5229](https://www.rfc-editor.org/rfc/rfc5229.html) | Implemented, advertised: `set` with all six modifiers, the `string` test, per-script scope, match captures and execution-time expansion in condition and action strings, `fileinto`/`redirect` targets, vacation strings, metadata and special-use attributes, comparator and envelope-part selectors; values and captures stay octets, strict UTF-8 only at textual runtime boundaries; `:length` counts valid UTF-8 scalar values and each invalid octet as one character; a decimal capture reference that overflows the machine index type is rejected at load | A live ManageSieve wire run with a variables script and a third-party client remain outside this profile; the `variables.*` namespace has no writable members. |
| `encoded-character` | [RFC 5228 §2.4.2.4](https://www.rfc-editor.org/rfc/rfc5228.html#section-2.4.2.4) | Implemented, advertised: a case-sensitive `require "encoded-character"` decodes `${hex:...}` to arbitrary octets and `${unicode:...}` to UTF-8 scalar values in string tokens after the quoted escape and dot-unstuffing, before the variable expansion; malformed sequences stay literal and a non-scalar Unicode value is a parse error; a decoded non-UTF-8 value in a text-only field is a parse error | A live ManageSieve wire run with raw octets and a third-party client remain outside this profile; the full RFC conformance corpus is not formalized. |
| `body` | [RFC 5173](https://www.rfc-editor.org/rfc/rfc5173.html) | Implemented, advertised: `:raw` searches the undecoded body after the first empty line; `:text` is the `:content "text"` subset; `:content` filters MIME parts by type or type/subtype with `variables` expansion in keys and content types; matches never cross part boundaries, multipart parts are searched by prologue and epilogue, `message/rfc822` and `message/global` by the nested header, other leaves by the transfer-decoded bytes with UTF-8 conversion for `text/*` and a local raw byte fallback; wildcards do not set match variables; MIME bounds of 16 levels and 256 parts, scan budget of 8 message sizes clamped to 16-256 MiB and 16 million shared glob steps | A live ManageSieve wire run with a body script and a third-party client remain outside this profile; the full RFC conformance corpus is not formalized; a part that cannot be decoded uses a local byte fallback rather than a converted string. |
| `reject`, `ereject` | [RFC 5429](https://www.rfc-editor.org/rfc/rfc5429.html) | Implemented, advertised: separate `reject` and `ereject` actions; an all-recipient protocol refusal returns SMTP 550 with enhanced status 5.7.1 on every line and multiline continuation; `ereject` replaces a non-ASCII SMTP reason with an ASCII fallback; a partial multi-recipient refusal or a non-ASCII `reject` reason accepts the message and publishes a failure DSN with the reason; `reject` is limited to one occurrence per script and is incompatible with `vacation` | A live ManageSieve wire run and SMTP refusal acceptance with a third-party client remain outside this profile; the RFC 5429 MDN fallback and UTF-8 SMTP response negotiation are not implemented; the rejection DSN is a failure DSN, not an MDN. |
| `imap4flags` | [RFC 5232](https://www.rfc-editor.org/rfc/rfc5232.html) | Implemented, advertised: `setflag`, `addflag`, `removeflag`, `hasflag`, `keep :flags` and `fileinto :flags` write the durable mailbox link flags and keywords | The independent client interoperability and the flag semantics of an already delivered message remain outside this profile. |
| IMAP events | [RFC 6785](https://www.rfc-editor.org/rfc/rfc6785.html) | Not implemented, not advertised | A defined event context for the Sieve execution is required; the IMAP flags themselves are provided by the already advertised `imap4flags` extension. |
| `mailboxid` | [RFC 9042](https://www.rfc-editor.org/rfc/rfc9042.html) | Implemented, advertised: server-generated RFC 8474 MAILBOXID derived from the account and the stable folder ID; `fileinto :mailboxid` resolves the matching mailbox and falls back to the positional mailbox, including `:create` with a new server-generated ID; `mailboxidexists` requires every listed ID; `:mailboxid` with `:specialuse` is rejected | IMAP OBJECTID (RFC 8474) and retrieval of MAILBOXID by a client are not implemented; a live ManageSieve wire run and a third-party client remain outside this profile. |
| Mailbox metadata | [RFC 5490](https://www.rfc-editor.org/rfc/rfc5490.html) | Implemented, advertised: the `mailbox` capability provides `fileinto :create` and `mailboxexists`; `mboxmetadata` provides `metadata` and `metadataexists` over the durable Store annotations of the delivering account | The `servermetadata` capability of the same RFC, a live ManageSieve wire run of a metadata script and client interoperability remain outside this profile. |
| Special-use delivery | [RFC 8579](https://www.rfc-editor.org/rfc/rfc8579.html) | Implemented, advertised: `specialuse_exists` checks the special-use attributes of a named mailbox or of the account's mailboxes, and `fileinto :specialuse` resolves the mailbox through the typed Store folder catalog, prefers the positional default mailbox when it carries the attribute, and assigns the attribute to a mailbox created by `:create` after a fallback | Constant attribute literals are checked on upload, so an invalid literal is rejected earlier than the runtime check of RFC 8579 §4; a substituted template is checked at runtime. A live ManageSieve wire run and client interoperability remain outside this profile. |

### Server position and implementation history

The RFC Editor points to the RFC 5229, 5429, 6785 and 9042 as the updates of the RFC 5228.
The table also includes the RFC 5173 and the basic widely used extensions;
the other Sieve standards, their dependencies and the errata require a further audit.
As of the date of this record the correct position of the server is a partial implementation with a narrow
list of the advertised extensions, not a full modern Sieve profile.

T421 added a helper in `src/sieve/matching/glob.rs` that returns the byte
captures for the `*` and the `?` as the existing whole-string matcher executes.
T422 wired these results into the per-script execution state: the capture zero
contains the matched input, the subsequent captures follow the order of the wildcards;
an erroneous match does not overwrite the state, and the composite tests
preserve the mandatory left-to-right order and the short-circuit.

### RFC 5229 Variables: byte-exact profile

**State after T471.** `variables` is advertised. The per-script `VariableStore`
stores and expands octets: `set` validates the constant name, expands the
current values once, applies the six modifiers in the RFC precedence and stores
the result. `:lower`, `:upper`, `:lowerfirst` and `:upperfirst` change US-ASCII
letters only, `:quotewildcard` prefixes `*`, `?` and `\`, and `:length` returns
the decimal character count, where a valid UTF-8 scalar value is one character
and each invalid octet is one character. Values are truncated to 4000
characters, at most 128 names are stored and one expansion is limited to 65536
characters; exceeding the expansion limit is a typed `VariableRuntime` failure.
A reference is resolved in one pass: an unknown name or an unavailable capture
index expands to an empty string, a malformed reference stays literal, and
`${variables.*}` has no writable members while an unsupported namespace is
rejected at script load. Decimal references accept leading zeroes; an index
within the machine index type but outside the current capture list expands to
an empty string, while a decimal reference that overflows the machine index
type is rejected at script load.

The conditions `header`, `address`, `envelope` and `exists` expand their string
arguments right before evaluation, only when the script requires `variables`;
`metadata`, `metadataexists`, `specialuse_exists` and `fileinto :specialuse`
do the same. `fileinto`, `redirect` and all string fields of `vacation` are
expanded at the action statement and re-pass the path, mailbox and MIME checks;
a redirect still passes the Store allowlist and hop limit. Comparator,
envelope-part and metadata/special-use selectors are expanded at condition time
and re-parsed into the supported values; an unknown result raises the typed
runtime error. Backslash quoting and the RFC 5228 `encoded-character` decoding
run before the variable expansion. The `string` test preserves whitespace,
compares octets without lossy UTF-8, updates the captures on a successful
`:matches` and takes part in short-circuit evaluation.

Strict UTF-8 is required only where a runtime value is textual: header and
address names, `exists` header names, comparator and envelope-part selectors,
mailbox and redirect targets, metadata and special-use attributes, and the
`vacation` subject and sender. Every other string stays arbitrary octets
through the lexer, store, matching and actions. T443 added a limited ManageSieve
-> SMTP -> IMAP wire acceptance for dynamic selectors, but it does not cover
raw octets and was written while the capability was not advertised. The
remaining boundary is a live ManageSieve wire run with a raw-octet variables
script, a third-party client and a formal RFC conformance corpus.

### RFC 5228 encoded-character: byte-exact profile

**State after T471.** `encoded-character` is advertised. An initial
case-sensitive `require "encoded-character"` enables `${hex:...}` octets and
`${unicode:...}` UTF-8 scalar values in every string token after the quoted
escape and the dot-unstuffing, before the RFC 5229 variable expansion. Marker
names are case-insensitive, malformed sequences stay literal, nested sequences
follow the RFC, and a well-formed invalid Unicode scalar is a parse error. The
decoded octets reach the byte-valued AST fields: `set`, the `vacation` strings,
the matcher keys, the `fileinto`/`redirect` targets and the metadata and
special-use arguments; a decoded value for a field that must be UTF-8 text is
rejected as a parse error, covered by
`decoded_non_utf8_octets_are_rejected_in_text_only_fields`. Strict UTF-8 at
runtime is applied only where a boundary needs text. The vectors are covered by
`src/sieve/encoded_character_tests.rs` and the affected action, vacation and
variables suites; a live ManageSieve run with raw octets and a third-party
client remain outside this profile.

### RFC 5173 body: bounded profile

**State after T472.** `body` is advertised. The `body` test accepts the match
tags and the transform tags in any order: `:raw`, `:text` and `:content` with a
string-list of content types, with `:text` as the default transform. A repeated
transform is a parse error, an unknown tag is an error, and an empty content
type list is a validation error; keys, content types and the comparator are
expanded under `variables` at execution time.

`:raw` searches the undecoded octets after the first empty line, found by a
scanner that treats an empty line, or a line with only CR, as the terminator,
so a message whose header block is not a valid CRLF header is still searchable
(RFC 5173 §5.1). A header-only message has no body and never matches, even
against an empty key. `:text` is the `:content "text"` subset. `:content` uses
the MIME tree of the message: an empty spec matches every part, a spec with one
slash matches a type/subtype pair, a spec without a slash matches the type, and
a spec with more than one slash or a leading or trailing slash matches nothing;
type comparison is ASCII case-insensitive. Matches never cross a part boundary.
A multipart part is searched by its prologue and epilogue, a `message/rfc822`
or `message/global` part by the header of the nested message, and every other
leaf by its transfer-decoded bytes. A `text/*` leaf is converted to UTF-8
through its charset (default `us-ascii`); a part whose charset is unknown or
whose decoding fails falls back to its decoded or raw bytes locally instead of
a converted string. Every child is visited, and the wildcards never update the
match variables (RFC 5173 §6).

The MIME tree is built once per execution and is limited to 16 levels and
256 parts. Each execution has a scan budget of 8 message sizes clamped to
16-256 MiB and a shared glob step budget of 16 000 000 steps across the
evaluations of one script; exceeding either budget ends the execution with the
typed `matcher-work-limit` error, which the delivery planner turns into an
implicit keep and a diagnostic.

Covered by `src/sieve/body_tests.rs` (10 tests), the parser tests
`body_requires_capability_and_valid_transform_tags` and
`body_validates_variable_namespaces_and_dynamic_comparator`, the shared glob
budget test in `src/sieve/matching.rs`, the Store delivery test in
`src/store/sieve_body_tests.rs`, the updated ManageSieve capability test and
the blackbox Python capability expectations. **Boundary:** a live ManageSieve
wire run with a body script, a third-party client and a formal RFC 5173
conformance corpus remain outside this profile.

### RFC 5429 reject and ereject: protocol refusal profile

**State after T473.** `reject` and `ereject` are advertised as separate
capabilities. Both actions take one string reason and no tagged arguments; the
capability of the same name must be required. The literal reason must be valid
UTF-8 unless `variables` is required and the reason contains a variable
template, and the expanded reason must be valid UTF-8 at execution time
(`variables-runtime-error` otherwise). A script may contain at most one
`reject` or `ereject` action, checked at load, and neither is allowed together
with `vacation`; a second refusal reached in a constructed AST is rejected by
the executor with `reject-limit`. Executing a refusal clears the implicit keep,
the flags and every delivery action planned before it, and later delivery
actions are ignored; `set` and `stop` keep their ordinary execution order.

The delivery boundary decides between a protocol refusal and an accepted
message. When every recipient refuses and every reason is protocol-eligible
(`reject` with a US-ASCII reason, or `ereject` with any reason where a non-ASCII
reason is replaced with the ASCII fallback `message refused by recipient
policy`), the Store writes nothing and the SMTP answer is 550 with the enhanced
status `5.7.1` on every line; a reason split by CRLF becomes an RFC 5321
multiline reply with `550-` continuation lines and a final `550 ` line. Each
SMTP reason line is trimmed, tabs and control characters become spaces and a
line longer than 400 characters is split. A partial multi-recipient refusal, or
a non-ASCII `reject` reason, accepts the message and publishes a failure DSN to
the reverse-path with the original recipient, the human-readable reason and
`Action: failed`, `Status: 5.7.1`; the DSN follows the RFC 3461 rules: an empty
reverse-path and a NOTIFY policy without FAILURE suppress it. The reason in the
DSN is normalized to CRLF with control characters except tab replaced by
spaces, and the MIME boundary avoids the reason bytes. When no message was
accepted (`source_transaction` is zero) and a rejection DSN cannot be queued,
the delivery returns an error instead of a silent SMTP success; after an
accepted message a DSN publication error is logged. The RFC 5429 semantic MDN
fallback is not generated: the rejection is reported by a failure DSN, and an
SMTP UTF-8 response negotiation is not implemented.

Covered by `src/sieve/reject_tests.rs` (7 tests), the Store tests in
`src/store/sieve_reject_tests.rs` (4 tests), `src/storage_worker/reject_reply_tests.rs`
(5 tests), `src/storage_worker/sieve_reject_tests.rs` (5 tests), the Linux
reactor test `src/reactor/smtp_hook_tests.rs` (2 tests, multiline 550 reply),
the updated ManageSieve capability test and the blackbox Python capability
expectations. **Boundary:** a live ManageSieve wire run with reject or ereject
scripts, a third-party client and an independent SMTP refusal acceptance remain
outside this profile; the blackbox Python capability expectations were updated
but not executed.
### RFC 9042 mailboxid: stable server OBJECTID profile

**State after T474.** `mailboxid` is advertised. The server generates the RFC 8474
MAILBOXID of a folder from the account and the stable numeric folder ID:
`M` + hex(account bytes) + `_` + decimal folder ID. The value uses only
`[A-Za-z0-9_-]`, starts with a letter and is at most 150 characters for the
accepted account limit, so it is a valid OBJECTID. It survives a rename, is not
reused after a delete and differs between accounts; no extra field is stored in
the folder journal.

`fileinto :mailboxid <objectid> <mailbox>` first looks up a folder of the
account by the ID. If a valid ID matches, that folder is the target and the
positional mailbox is not used; the target is not created and `:create` has no
effect. If the ID is malformed or no folder matches, the action proceeds as a
plain `fileinto` on the positional mailbox: with `:create` a missing positional
mailbox is created and receives a new server-generated MAILBOXID. Combining
`:mailboxid` and `:specialuse` on one `fileinto` is rejected at load. The
`mailboxidexists <string-list>` test is true only when every element is the
MAILBOXID of an existing folder of the account. Constant objectid literals are
validated on upload (1 to 255 characters of the OBJECTID alphabet), while a
literal containing a `${...}` template is accepted when `variables` is required
and the expanded value is validated at execution time; an invalid or missing
expanded value makes `fileinto :mailboxid` fall back to the positional mailbox
and makes `mailboxidexists` false.

The offline command `mailbox-ids <data-dir> <account>` prints the folder names
and their server MAILBOXIDs as TSV. Covered by `src/mailbox_id_tests.rs`
(2 tests), `src/sieve/mailbox_id_tests.rs` (3 tests),
`src/store/sieve_mailbox_id_tests.rs` (2 tests), the CLI test in
`src/main_mailbox.rs` (1 test), the updated ManageSieve capability test and the
blackbox Python capability expectations. **Boundary:** IMAP OBJECTID (RFC 8474)
is not implemented or advertised, so a client cannot retrieve MAILBOXID over
IMAP and the offline command is the only server interface for it; a live
ManageSieve wire run with a mailboxid script and a third-party client remain
outside this profile.
### Historical record T421-T429

The historical record T421-T429 below describes the state at the dates of those stages;
its conclusions about the complete absence of the `set`/`string` are superseded by the current status above.
Before enabling the capability the following was required:
the one-pass interpretation of a variable-ref (an unknown variable
becomes an empty string, an incorrect reference remains as is), the case-
insensitive names, the extension only after the handling of the quoting/encoded-character,
the runtime expansion at the moment the command is reached, the `set` only with a constant
valid name and a ban on changing the match variables, a `string` test without
an implicit trim, and all the six modifiers with the RFC precedence and a ban on the two
modifiers of the same precedence. The runtime must support at least 128 distinct
variables, 32 ASCII characters of the name and 4000 characters of the value, as well as the `${0}`
and the decimal match-indexes; the leading zeroes are allowed, a missing index
is expanded into an empty string.
The behaviour of the Unicode character length and the bounded
memory expansion have to be fixed separately. As long as these requirements are not verified together, the `variables`
must remain non-advertised.

### Evolution of VariableStore and matcher backtracking

T425 added an independent `VariableStore`: the ASCII case-insensitive names,
up to 128 variables, the names up to 32 characters, the stored values are truncated to
4000 Unicode scalar values. The `expand` performs a single pass, expands the numeric
captures and the named references, leaves the incorrect references and returns an empty
string for the unknown valid names. The numeric references accept any decimal
representation of the index, including the leading zeroes; an unavailable or
an overflowing machine-type index is expanded into an empty string. A separate
local limit of the result -
65 536 characters; its excess returns a typed error. This is a tested
library core, but not a part of the AST/executor pipeline. In particular, the lexer does not yet
pass the provenance of the escaping/encoded-character, the parser does not parse and
validate the variable references, and the engine is not connected to the typed errors of the parser.
T426 added the typed errors into the
engine for a valid namespace reference without an enabled namespace extension;
the parser-time diagnostics are still missing. The previous T426/T427 wrongly
interpreted the numeric references as a single digit or a syntax error; the RFC 5229
allows the leading zeroes and expands an unavailable index into an empty string.
The discrepancy was corrected in T428. The `set` and the `string` are absent, so the
capability remains hidden.

T428 also replaced the greedy glob capture matching with the backtracking, in order to
comply with the non-greedy distribution of the wildcard captures and to reset the values of
the failed branches. The search is limited to one million steps. T429 corrected the path of
the budget exhaustion: the matcher returns a typed work-limit error, the evaluator
passes it as the `ExecutionError::MatcherLimit`, and the delivery planner chooses the
implicit keep and writes a diagnostic instead of a false `NoMatch`. A Store integration
test verifies that a partial `discard` is not applied, the message stays in the
INBOX, and the typed diagnostic is read after reopening the Store.

## Base RFC 5228: address lists

The Sieve `address` uses the common RFC 5322 mailbox parser. Before T424 the projection
was limited to the first 64 mailboxes and silently ignored the rest of the
valid header, which contradicted the rule of "any address/key match". The limit
was removed; the cost is limited by the maximum size of an accepted message
(25 MiB). A regression test verifies the preservation of the 65th address. This eliminates
only the hidden truncation and is not a claim of the full compatibility of the
address-test with the RFC 5228.

---

[Documentation navigation](README.md) · [Project status](../STATUS.md) · [README](../README.md)
