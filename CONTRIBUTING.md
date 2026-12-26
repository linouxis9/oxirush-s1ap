# Contributing to oxirush-s1ap

## Pull requests

Add a test for what you change. Sign off with `git commit -s` to certify the contribution under
the [Developer Certificate of Origin](https://developercertificate.org/).

## Tests

```sh
cargo test
cargo test --all-features
```

Allow about 3 GiB of memory to compile all features.

## Generated code

The generator writes these files from the ASN.1 of TS 36.413 V19.2.0, clause 9.3.
Change the generator or the ASN.1 source to update them.

| File | Contents |
|------|----------|
| `src/s1ap.rs` | The types and their codecs |
| `src/registry.rs` | The messages and the IEs, for the macros and `check` |
| `src/inspect_registry.rs` | The types and their members, for the feature `inspect` |
| `rasn/src/bindings.rs` | The same types for rasn, for the benchmarks |
| `fuzz/names.dict`, `fuzz/octets.dict` | The dictionaries of the fuzz targets |

The generator is in [oxirush-aper](https://github.com/linouxis9/oxirush-aper). Clone it beside
this repository at the commit in `build/revisions`. Use the same Rust 1.88 toolchain as the
reproduction workflow.

```sh
curl -A "Mozilla/5.0" -O https://www.3gpp.org/ftp/Specs/archive/36_series/36.413/36413-j20.zip
python3 ../oxirush-aper/protocols/build/extract_asn1.py 36413-j20.zip
sha256sum --check build/asn1.sha256
CARGO="$(command -v cargo)" cargo run --locked --manifest-path build/Cargo.toml
rustfmt --edition 2024 src/s1ap.rs src/registry.rs src/inspect_registry.rs \
    rasn/src/bindings.rs
python3 ../oxirush-aper/protocols/tests/extension_sets.py s1ap
```

The ASN.1 modules are not in the repository, because their text belongs to 3GPP.
`build/asn1.sha256` has their digests, and the generator refuses other modules.

The `Reproduce` workflow fails if the generated files differ. The association check compares
procedures, object sets and extension owners against the ASN.1 modules.

## What is shared with oxirush-ngap

The shared code and workflows live in oxirush-aper.

| Directory of oxirush-aper | Contents |
|------|----------------|
| `src/protocol/`, `src/check.rs`, `src/inspect/` | The methods of a PDU, the macros, `check` and the JSON trees |
| `generator/` | The generator. `build/main.rs` here has the part for S1AP |
| `protocols/build/`, `protocols/tests/` | The scripts for the ASN.1, the revisions, the package and the fixtures |
| `protocols/fuzz/`, `protocols/benches/` | The fuzz targets and the benchmarks |
| `.github/workflows/` | The jobs that the workflows here call |

### Use another revision of oxirush-aper

1. Write the commit in `build/revisions`, and check it out beside this repository.
2. Run `python3 ../oxirush-aper/protocols/build/pin.py`. It writes the commit in `Cargo.toml` and
   in the workflows.
3. Generate the code again.
4. Run `python3 ../oxirush-aper/protocols/build/pin.py --check` and commit the changes together.

This crate needs an exact version of oxirush-aper. Release oxirush-aper, oxirush-ngap and
oxirush-s1ap together.

## Fixtures

The tests read their inputs from `tests/fixtures/`.

| File | Contents |
|------|----------------|
| `messages.tsv` | 101 messages with only their mandatory IEs |
| `vectors.tsv` | 284 messages covering IE combinations, alternatives, bounds and long lists |
| `later.tsv` | 9 messages with additions of a later version |
| `captured.tsv` | 81 PDUs that the MME of Open5GS v2.8.0 sent |
| `trees.tsv` | Digests of each PDU tree and its re-encoded octets |
| `null_paths.tsv` | The paths of the values of the type NULL |
| `fuzzed.tsv` | PDUs that made a fuzz target fail |

pycrate 0.8.1 encoded the first three files from the ASN.1. `captured.tsv` comes from lab runs, with
test subscribers. Its PDUs are of 10 of the 101 messages. None comes from an eNB or from a
commercial network.

### Write the fixtures again

Extract the ASN.1 modules first as described in [Generated code](#generated-code).

```sh
python3 -m venv venv && venv/bin/pip install pycrate==0.8.1
venv/bin/python ../oxirush-aper/protocols/tests/fixtures/generate.py
```

Use `--check` to compare the files without overwriting them. Its first lines describe each kind of
vector, and what pycrate encodes in another way.

### Compare them with other implementations

The ordinary tests check re-encoding. Run these independent checks separately.

- pycrate writes the values of its vectors as JSON, and this crate encodes them:

  ```sh
  venv/bin/python ../oxirush-aper/protocols/tests/fixtures/generate.py --values values.jsonl
  REFERENCE_VALUES=values.jsonl cargo test --features inspect --test vectors -- --ignored
  ```

- Wireshark reads every fixture. This needs `tshark` and `text2pcap`:

  ```sh
  python3 ../oxirush-aper/protocols/tests/fixtures/dissect.py
  ```

## Compare decoded fields with Wireshark

Install TShark 4.6.4 and Python 3. Check out the oxirush-aper revision from `build/revisions`
beside this repository. Then run the comparison explicitly.

```sh
cargo test --features inspect --test wireshark -- --ignored --nocapture
```

The test compares `tests/wireshark/corpus.tsv` field by field. The test fails if no fields are compared
or a difference is missing from `tests/wireshark/known.tsv`. Set `S1AP_WIRESHARK_OUTPUT` to keep the
report and the field counts.

## Fuzzing

```sh
cargo install cargo-fuzz
../oxirush-aper/protocols/fuzz/seed.sh
cargo +nightly fuzz run decode -- -max_total_time=60 -max_len=4096 -dict=fuzz/octets.dict
cargo +nightly fuzz run edit -- -max_total_time=60 -max_len=1024 -len_control=0 -dict=fuzz/names.dict
```

`seed.sh` fills the corpora from the fixtures. No target may panic, and each one checks more:

| Target | Input | Check |
|--------|---|------------------------|
| `decode` | Any octets | A PDU encodes and decodes to the same PDU |
| `exact` | Any octets | A PDU encodes to the same octets, unless `check` finds a fault of the encoding |
| `json` | Any octets | The tree of a PDU gives the same PDU back, and every path selects its value |
| `paths` | Any path and value | The functions of `inspect` return a value or an error |
| `edit` | Edits of a fixture | Only the edited IEs change |
| `tree` | A tree with any IEs | Its PDU encodes and decodes to the same tree |
| `transfer` | Any octets inside a fixture | The PDU encodes and decodes to the same tree |
| `jer` | A fixture as pycrate writes it, with changes | The PDU encodes and decodes to the same tree |
| `walker` | Any octets in an IE | The tree and the typed decoder read the same value |
| `generated` | A generated message | The tree round-trips and the checker reports only expected deviations |

The Fuzz workflow sets the duration and target list for CI.

## Benchmarks

The benchmark package in `benches/` uses the same oxirush-aper checkout.

```sh
cd benches
cargo bench --bench codec -- decode/            # time
cargo bench --bench allocations                 # allocations
cargo bench --bench erab                        # S1AP bearer lists
cargo bench --bench heap -- to-tree/fixtures    # where they are made
```

To profile an operation with [pprof](https://crates.io/crates/pprof):

```sh
cargo bench --bench codec -- --profile-time 10 to-tree/fixtures
go tool pprof -top target/criterion/to-tree/fixtures/profile/profile.pb
```

With `PROFILE=flamegraph` in the environment, it writes a `flamegraph.svg` instead. See
[`benches/README.md`](benches/README.md) for the figures.
