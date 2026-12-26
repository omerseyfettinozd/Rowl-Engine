# accesskit_android 0.10.0

From https://crates.io/crates/accesskit_android/0.10.0 (MIT or Apache-2.0).

One change, in `src/inject.rs`: the loader of the class inside `classes.dex` has the loader of the
system as its parent and not `null`. With `null`, Android 9 does not find its own `View` from there,
and the game would not begin. Can go when AccessKit does the same.
