A certificate authority and a localhost certificate made only for the TLS tests (src/tls.rs). They secure nothing else.

pins/: test roots and www.youtube.com/localhost certificates for the pinning and 限制 CA 信任范围 tests (src/tls_tests.rs): a pinned root, another root, and a CA with C=CN under the other root.
