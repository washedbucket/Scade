# Benchmarks

Compared with: gortex and graphify.

Measured on Windows 11, 12 threads, 32 GB RAM, RTX 4050, with other programs running. Lower is better.

Indexing 216 Rust files.

| case | ours | gortex | graphify |
|---|---|---|---|
| index time | 0.48 s | 10.8 s | 47.7 s |
| peak RAM | 18 MB | 933 MB | not measured |

gortex also builds a semantic layer that Scade does not.
