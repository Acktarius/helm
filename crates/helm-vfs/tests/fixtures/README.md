# Archive test fixtures

| File | Source | Notes |
| ---- | ------ | ----- |
| `version.rar` | Sample from the [`unrar`](https://crates.io/crates/unrar) crate test data (`data/version.rar`) | Tiny RAR4 with member `VERSION` / payload `unrar-0.4.0`. Used only when building `helm-vfs` with `--features unrar`. |

The `zip-zipcrypto.zip`, `zip-aes128.zip`, `zip-aes192.zip`, and
`zip-aes256.zip` fixtures were created and tested with 7-Zip 25.01. Each holds
`member.txt` with the ASCII line `Helm ZIP interoperability fixture.` followed by
LF. The synthetic password is `helm-fixture`. The ZipCrypto fixture uses Store
(`-mx=0`). Python's `zipfile` independently confirmed that `wrong-fixture-797`
passes its ZipCrypto header check and then fails CRC for this exact fixture.
