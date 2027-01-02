# Dependencies

Every other package that reaches your machine with heic-rs 0.2.3: all levels, run-time and build-time, default features, 64-bit Linux.
Both counted in the same way on 1 January 2027:

| | packages besides itself |
|---|---:|
| heic-rs 0.2.3 | 6 |
| heic 0.2.1, with the decoder it needs (`backend-rust`) | 24 |

With default features off there are none.

| Package | What it does here | Contains | Published by |
|---|---|---|---|
| `crossbeam-deque` 0.8.8 | rayon's work queues | `unsafe`, build script | Jeehoon Kang, Amanieu d'Antras, Taiki Endo |
| `crossbeam-epoch` 0.9.21 | Memory reclamation for those queues | `unsafe`, build script | Jeehoon Kang, Amanieu d'Antras, Taiki Endo |
| `crossbeam-utils` 0.8.23 | Helpers for both | `unsafe`, build script | Jeehoon Kang, Amanieu d'Antras, Taiki Endo |
| `either` 1.19.0 | Part of rayon | `unsafe` | bluss, Josh Stone, Jack Wrenn |
| `rayon-core` 1.13.0 | rayon's thread pool | `unsafe`, build script | Josh Stone, Niko Matsakis |
| `rayon` 1.12.0 | Runs independent pieces of work on several threads | `unsafe` | Josh Stone, Niko Matsakis |

**Why they stay.** A photograph from a phone is a grid of tiles, and rayon decodes them on several threads. Doing the
same
on threads that stay alive, with borrowed data, takes `unsafe` code, which this crate forbids. Turn off the feature
`parallel` and all six are gone.

An exact pin (`"=0.2.3"`) means that no later version reaches you before you choose it. It does not fix the packages
heic-rs itself needs; your `Cargo.lock` does. That lock file lists 6 other packages, the ones in the table above.
