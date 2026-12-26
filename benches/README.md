# Benchmarks of oxirush-s1ap

The tables below were measured on 2026-11-15 with oxirush-s1ap 0.6.0 at `24ee03c`.
They do not measure the current development version.

The benchmark used core 3 of an Intel Xeon E5-2680 v4 (Broadwell, 2.4 GHz) in a KVM
guest on NUMA node 0, with Linux 7.0 and Rust 1.100.0.

Run the comparison from the repository root with oxirush-aper checked out beside it.
The script downloads the other implementations. The current harness uses rasn 0.30.
The published table used rasn 0.29.

```sh
python3 ../oxirush-aper/protocols/benches/compare/compare.py --core 3
```

## E-RAB list checks

Run `cargo bench --manifest-path benches/Cargo.toml --bench erab`. The input sizes are
1, 16 and 256 items. Repeated bearer IDs exercise the list's ASN.1 bounds and do not
describe a UE with 256 distinct bearers.

The benchmark checks the expected item counts and distinguishes a wrong first or last item.
It reports allocations and separates typed reads, structure and value checks, inspection and edits.

## The six PDUs

Each implementation decodes a PDU with all its IEs as their types, and encodes it from the values
of its IEs. The PDUs are in `compare/pdus.tsv`.

The column "the envelope alone" is `S1APPDU::decode`, which leaves the IEs as octets.

Decoding, ns per call:

| PDU (octets) | this crate, the envelope alone | this crate | rasn 0.29 | hampi 0.7.2 | asn1c (Open5GS 2.8.0) | pycrate 0.8.1 |
|---|---|---|---|---|---|---|
| DownlinkNASTransport (73) | 30 | 185 | 1,100 | 1,654 | 3,633 | 124,940 |
| InitialContextSetupRequest (197) | 30 | 464 | 3,484 | 6,226 | 10,326 | 406,374 |
| S1SetupResponse (45) | 30 | 470 | 1,892 | 2,842 | 4,231 | 175,564 |
| HandoverRequest (146) | 31 | 552 | 4,224 | 6,508 | 11,122 | 472,698 |
| UEContextReleaseCommand (21) | 30 | 224 | 952 | 1,240 | 2,716 | 120,403 |
| InitialUEMessage (48) | 30 | 274 | 2,208 | 2,706 | 5,057 | 215,092 |

Encoding, ns per call:

| PDU (octets) | this crate | rasn 0.29 | hampi 0.7.2 | asn1c (Open5GS 2.8.0) | pycrate 0.8.1 |
|---|---|---|---|---|---|
| DownlinkNASTransport (73) | 161 | 2,222 | 2,576 | 2,492 | 81,502 |
| InitialContextSetupRequest (197) | 334 | 4,316 | 7,370 | 6,390 | 257,612 |
| S1SetupResponse (45) | 206 | 2,598 | 2,834 | 2,258 | 112,376 |
| HandoverRequest (146) | 385 | 5,350 | 7,838 | 6,560 | 293,377 |
| UEContextReleaseCommand (21) | 170 | 1,874 | 1,970 | 1,628 | 79,536 |
| InitialUEMessage (48) | 204 | 2,992 | 3,574 | 2,902 | 129,785 |

## How it was measured

- Time: the median of ten rounds. In a round, each operation of each implementation runs for about
  0.2 s, in turns.
- Two times count as equal if their medians are within 10 % or their ranges overlap. None here
  does.
- Allocations: a counting allocator.

| Implementation | Version |
|---|---|
| rasn, hampi | 0.29.0 and 0.7.2, from crates.io |
| asn1c | The generated code of Open5GS v2.8.0 |
| pycrate | 0.8.1, with Python 3.14 |

## Reading the IEs

There are three ways to read an IE. The table has the time of each, for the first IE and for
all IEs of a message:

- "message, macro": `decode_value()`, then the macro on the message.
- "PDU, macro": the macro on the PDU, `extract_s1ap_ies!(pdu, ...)`.
- "`ie`": `ie::<T>()` of the PDU.

| Message | First IE: message, macro | PDU, macro | `ie` | Every IE: message, macro | PDU, macro |
|---|---|---|---|---|---|
| An INITIAL CONTEXT SETUP REQUEST of 8 E-RABs | 186 ns | 63 ns | 48 ns | 676 ns | 518 ns |
| An E-RAB SETUP REQUEST of 8 E-RABs | 132 ns | 47 ns | 48 ns | 371 ns | 274 ns |
| A HANDOVER REQUIRED of a container of 4,000 octets | 158 ns | 54 ns | 48 ns | 454 ns | 320 ns |
| A PAGING of 16 tracking areas | 152 ns | 54 ns | 49 ns | 509 ns | 399 ns |

`items::<L>()` reads the eight E-RABs of the E-RAB SETUP REQUEST in 1,396 ns, without an allocation.
Decoding the whole message and then each item takes 1,301 ns and two allocations.

```sh
cd benches && cargo run --release --bin readers --features readers
```

## Checking a PDU

`check()` decodes each IE that the message can have, and `check_structure()` does not:

| PDU (octets) | `check()` | Allocations | `check_structure()` | Allocations | `check()` / `check_structure()` |
|---|---|---|---|---|---|
| DownlinkNASTransport (73) | 862 ns | 7 | 294 ns | 3 | 2.9x |
| InitialContextSetupRequest (197) | 1,996 ns | 13 | 410 ns | 3 | 4.9x |
| S1SetupResponse (45) | 1,178 ns | 12 | 262 ns | 3 | 4.5x |
| HandoverRequest (146) | 2,540 ns | 17 | 440 ns | 3 | 5.8x |
| UEContextReleaseCommand (21) | 655 ns | 5 | 234 ns | 3 | 2.8x |
| InitialUEMessage (48) | 1,195 ns | 8 | 330 ns | 3 | 3.6x |

```sh
cd benches && cargo run --release --bin checks
```

## Building the crate

A clean `cargo build -j 5` of the crate and its dependencies, on five cores with Rust 1.88. The
last column is without debug information:

| Build | Time | Peak memory | Peak memory, `CARGO_PROFILE_DEV_DEBUG=0` |
|-------|------|-------------|------------------------------------------|
| No feature | 10 s | 0.63 GiB | 0.56 GiB |
| `inspect` | 20 s | 0.95 GiB | 0.80 GiB |
| `inspect`, `--release` | 33 s | 0.89 GiB | the same |

```sh
python3 ../oxirush-aper/protocols/benches/build_cost.py +1.88.0 --features inspect
```

## A very large message

The input has 65,535 empty IEs and occupies 393 KB. This measurement is specific to
that message.

| Operation | Time |
|---|---|
| `decode` | 0.04 ms |
| `check` | 13.4 ms |
| `to_tree` | 27 ms, with 9.4 MB of memory |
| `from_tree` | 11.9 ms |
| `inspect::paths` | 29 ms |
| An edit at a path | 0.011 ms |

```sh
cd benches && cargo bench --bench scale
```
