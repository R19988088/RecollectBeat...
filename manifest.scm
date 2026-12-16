;; Host toolchain of the Rust workspace. `.envrc` loads this file through `use guix`,
;; and `guix shell` picks it up once the directory is authorized.
;;
;; The Guix rust only carries the x86_64-unknown-linux-gnu target, so the Android and
;; wasm32 cross builds run on rustup instead (player/scripts/build-rust.sh and
;; viewer/scripts/build.sh).
(specifications->manifest
 '(
   ;; rustc, cargo, and the clippy / rustfmt components.
   "rust"
   "rust:cargo"
   "rust:tools"
   ;; rbaudio links ALSA on Linux hosts; alsa-sys locates it through pkg-config.
   "alsa-lib"
   "pkg-config"
   ;; Host C toolchain for the rustup-driven cross builds, which link host-side
   ;; programs with the ambient cc.
   "gcc-toolchain"
   ;; justfile recipes run under bash.
   "bash"
   "just"))
