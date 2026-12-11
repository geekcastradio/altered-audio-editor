# Altered Audio Editor 0.74.15

The Windows build is meant to include ASIO again.

## Fixed

- The ASIO build step now gets the SDK include path, with forward slashes, and tolerates the build machine's older LLVM. 0.74.11 to 0.74.13 shipped without ASIO. If this release also has no ASIO, the release page says so.
