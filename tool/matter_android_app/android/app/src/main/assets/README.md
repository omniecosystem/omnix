# Test-only attestation root

`Chip-Test-PAA-NoVID-Cert.der` is the public test PAA certificate from the
Apache-2.0 licensed project-chip/connectedhomeip SDK, revision
`0fa0eb338e20dad90b269149581c693a970a03cc`, path
`credentials/development/paa-root-certs/Chip-Test-PAA-NoVID-Cert.der`.

SHA-256: `178632f8f235c0fa6a820de1d4c9b69568e2d16b7c2912b22f056136df75babc`.
SKID: `785ce705b86b8f4e6fc793aa60cb43ea696882d5`.

No private key is included. Trusting this public **test** root is appropriate
only for the disposable software-light qualification, never a production app.

`Chip-Test-PAA-FFF1-Cert.der` is also pinned from the same SDK revision and
directory for the official C++ lighting fixture's FFF1 development chain.
SHA-256: `369eef40616645e5bd3e1bc9db70815d6cf93e9a611973ac20c9cd14c8d60c37`.
The qualification trust delegate matches the requested SKID against these two
checksum-validated certificates; unknown roots remain rejected. Certificate
validation stays enabled. These assets belong only to this isolated test app.
